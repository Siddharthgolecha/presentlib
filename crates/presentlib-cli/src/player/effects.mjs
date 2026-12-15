// Canvas effects use normalized time and slide coordinates. The player owns animation clocks.

export const cssEffects = new Set(["fade", "cut", "push", "wipe", "cover", "reveal", "zoom"]);

export function directionVector(dir) {
  return [
    dir?.includes("right") ? 1 : dir?.includes("left") ? -1 : 0,
    dir?.includes("down") ? 1 : dir?.includes("up") ? -1 : 0,
  ];
}

export function artworkMode(effect) {
  if (!effect || cssEffects.has(effect.kind)) return null;
  if (effect.kind === "morph") return "morph";
  if (["conveyor", "pan", "ferris-wheel"].includes(effect.kind)
    || (effect.kind === "prism" && effect.option?.startsWith("content"))) return "foreground";
  return "slide";
}

const clamp = (v) => Math.min(1, Math.max(0, v));
const ease = (v) => v * v * (3 - 2 * v);
const mix = (a, b, t) => a + (b - a) * t;
const noise = (n) => (((n + 17) * 92821 ^ (n + 71) * 68917) >>> 0) % 32749 / 32749;

function image(ctx, img, w, h, alpha = 1) {
  if (!img || alpha <= 0) return;
  ctx.save();
  ctx.globalAlpha = clamp(alpha);
  ctx.drawImage(img, 0, 0, w, h);
  ctx.restore();
}

function polygon(ctx, points) {
  ctx.moveTo(...points[0]);
  for (const coordinates of points.slice(1)) ctx.lineTo(...coordinates);
  ctx.closePath();
}

function mask({ctx, incoming, w, h}, reveal) {
  ctx.save();
  ctx.beginPath();
  reveal(ctx);
  ctx.clip();
  image(ctx, incoming.image, w, h);
  ctx.restore();
}

function geometric(frame, t, effect) {
  const {w, h} = frame;
  const cx = w / 2;
  const cy = h / 2;
  mask(frame, (ctx) => {
    switch (effect.kind) {
      case "circle": ctx.arc(cx, cy, Math.hypot(cx, cy) * t, 0, Math.PI * 2); break;
      case "diamond": polygon(ctx, [[cx-w*t,cy], [cx,cy-h*t], [cx+w*t,cy], [cx,cy+h*t]]); break;
      case "plus":
        ctx.rect(cx*(1-t), 0, w*t, h);
        ctx.rect(0, cy*(1-t), w, h*t);
        break;
      case "strips": {
        const [dx, dy] = directionVector(effect.direction);
        const x = dx > 0 ? 0 : w;
        const y = dy > 0 ? 0 : h;
        const steps = 32;
        for (let row = 0; row < steps; row++) {
          const width = w * clamp(2*t-row/steps);
          ctx.rect(x - (dx < 0 ? width : 0), y + (dy > 0 ? row : -row-1)*h/steps, width, h/steps);
        }
        break;
      }
      default: {
        const horizontal = effect.option?.startsWith("horizontal");
        const inward = effect.option?.endsWith("-in") ?? false;
        if (horizontal) {
          if (inward) {
            ctx.rect(0, 0, w, h*t/2);
            ctx.rect(0, h*(1-t/2), w, h*t/2);
          } else ctx.rect(0, cy*(1-t), w, h*t);
        } else if (inward) {
          ctx.rect(0, 0, w*t/2, h);
          ctx.rect(w*(1-t/2), 0, w*t/2, h);
        } else ctx.rect(cx*(1-t), 0, w*t, h);
      }
    }
  });
}

function wheel(frame, t, effect) {
  const {w, h} = frame;
  const direction = effect.kind === "wheel-reverse" ? -1 : 1;
  const spokes = Number.parseInt(effect.option ?? "1", 10);
  const radius = Math.hypot(w, h);
  mask(frame, (ctx) => {
    if (effect.kind === "wedge") {
      ctx.moveTo(w/2,h/2);
      ctx.arc(w/2,h/2,radius,-Math.PI/2-Math.PI*t,-Math.PI/2+Math.PI*t);
      ctx.closePath();
      return;
    }
    for (let i = 0; i < spokes; i++) {
      const a = -Math.PI / 2 + i * (Math.PI * 2 / spokes);
      ctx.moveTo(w/2, h/2);
      ctx.arc(w/2, h/2, radius, a, a + direction * Math.PI * 2 / spokes * t, direction < 0);
      ctx.closePath();
    }
  });
}

function openingPanels({ctx,w,h,incoming,outgoing}, t, effect) {
  const vertical = effect.option === "vertical";
  const doors = effect.kind === "doors";
  const progress = clamp(t * 1.35);
  const traverse = (doors ? .27 : .51) * progress;
  const scale = (doors ? Math.cos(progress * Math.PI / 2) * .9 : 1) + (doors ? .1 : 0);
  const windowFade = doors ? 1 : 1-progress;
  if (!doors) {
    image(ctx,outgoing.image,w,h);
    image(ctx,incoming.image,w,h,t);
  }
  for (const side of [-1,1]) {
    const sx = vertical && side > 0 ? w/2 : 0;
    const sy = !vertical && side > 0 ? h/2 : 0;
    const sw = vertical ? w/2 : w;
    const sh = vertical ? h : h/2;
    const dw = vertical ? sw*scale : sw;
    const dh = vertical ? sh : sh*scale;
    const dx = vertical ? (side < 0 ? sw-dw : sx) + side*w*traverse : sx;
    const dy = vertical ? sy : (side < 0 ? sh-dh : sy) + side*h*traverse;
    ctx.save();
    ctx.globalAlpha = windowFade;
    ctx.drawImage(outgoing.image,sx,sy,sw,sh,dx,dy,dw,dh);
    if (effect.kind === "doors") {
      ctx.fillStyle = `rgba(0,0,0,${.38*Math.sin(Math.PI*progress)})`;
      ctx.fillRect(dx,dy,dw,dh);
    }
    ctx.restore();
  }
  panel(ctx,incoming.image,w,h,{x:0,y:0,scale:.12+.88*progress,alpha:progress});
}

function louvers({ctx,w,h,incoming,outgoing}, t, effect) {
  const horizontal = effect.option === "horizontal";
  const blinds = effect.kind === "blinds";
  const cols = blinds ? (horizontal ? 1 : 14) : 10;
  const rows = blinds ? (horizontal ? 12 : 1) : 7;
  const cw = w/cols, ch = h/rows;
  for (let row = 0; row < rows; row++) {
    for (let col = 0; col < cols; col++) {
      const offset = horizontal ? row/rows : col/cols;
      const progress = clamp(t*1.45-offset*.35-((row+col)%2)*.1);
      const tex = progress < .5 ? outgoing.image : incoming.image;
      const hinge = Math.abs(Math.cos(progress*Math.PI));
      const dw = horizontal ? cw : cw*hinge;
      const dh = horizontal ? ch*hinge : ch;
      const x = col*cw, y = row*ch;
      const dx = x+(cw-dw)/2, dy = y+(ch-dh)/2;
      ctx.drawImage(tex,x,y,cw,ch,dx,dy,dw+.4,dh+.4);
      ctx.fillStyle = `rgba(0,0,0,${.28*(1-hinge)})`;
      ctx.fillRect(dx,dy,dw+.4,dh+.4);
    }
  }
}

function patterned(frame, t, effect) {
  const {ctx, outgoing, incoming, w, h} = frame;
  const {kind, option} = effect;
  const horizontal = option === "horizontal";
  const strips = kind !== "dissolve";
  const count = kind === "comb" ? 8 : 120;
  const cols = strips ? (horizontal ? 1 : count) : 80;
  const rows = strips ? (horizontal ? count : 1) : 45;
  const cellW = w / cols;
  const cellH = h / rows;
  if (kind === "comb") {
    for (let i = 0; i < Math.max(cols, rows); i++) {
      const sign = i % 2 ? -1 : 1;
      const x = horizontal ? 0 : cellW * i;
      const y = horizontal ? cellH * i : 0;
      ctx.save();
      ctx.beginPath(); ctx.rect(x, y, cellW, cellH); ctx.clip();
      const offset = horizontal ? w : h;
      ctx.translate(horizontal ? sign*t*offset : 0, horizontal ? 0 : sign*t*offset);
      image(ctx, outgoing.image, w, h);
      ctx.translate(horizontal ? -sign*offset : 0, horizontal ? 0 : -sign*offset);
      image(ctx, incoming.image, w, h);
      ctx.restore();
    }
    return;
  }
  mask(frame, (path) => {
    for (let row = 0; row < rows; row++) {
      for (let col = 0; col < cols; col++) {
        const n = row * cols + col;
        const x = col * cellW;
        const y = row * cellH;
        if (t > noise(n)) path.rect(x,y,cellW+.25,cellH+.25);
      }
    }
  });
}

function mosaic({ctx,w,h,incoming,outgoing}, t, effect) {
  const honeycomb = effect.kind === "honeycomb";
  const vortex = effect.kind === "vortex";
  const hexagon = honeycomb || effect.option === "hexagon";
  const [dx,dy] = directionVector(effect.direction);
  const cols = honeycomb ? 16 : 40;
  const rows = honeycomb ? 10 : 24;
  const cw = w/(hexagon ? cols*.75 : cols), ch = h/rows;
  for (const [tex, entering] of [[outgoing.image,false],[incoming.image,true]]) {
    const progress = entering ? 1-t : t;
    for (let row = 0; row < (hexagon ? rows+1 : rows); row++) {
      for (let col = 0; col < cols; col++) {
        const n = row*cols+col;
        const x = hexagon ? (col*.75-.25)*cw : col*cw;
        const y = hexagon ? (row-(col%2 ? .5 : 0))*ch : row*ch;
        const coordinate = dx ? (dx < 0 ? col : cols-1-col)/cols : (dy < 0 ? row : rows-1-row)/rows;
        const delay = honeycomb || vortex ? noise(n)*.4
          : (entering ? 1-coordinate : coordinate)*.45+noise(n)*.25;
        const local = clamp((progress-delay)*1.95);
        if (local === 1) continue;
        const size = 1-local;
        ctx.save();
        if (vortex) {
          const cx = w*(.5+dx*.4), cy = h*(.5+dy*.4);
          const angle = local*(.75+noise(n+10));
          const px = (x+cw/2-cx)*size, py = (y+ch/2-cy)*size;
          ctx.translate(cx+px*Math.cos(angle)-py*Math.sin(angle),cy+px*Math.sin(angle)+py*Math.cos(angle));
          ctx.rotate(angle);
        } else {
          ctx.translate(x+cw/2,y+ch/2);
        }
        ctx.scale(size,size);
        if (!vortex) {
          const a = cw*.53, b = ch*.53;
          ctx.beginPath();
          if (hexagon) {
            polygon(ctx,[[-a,0],[-a/2,-b],[a/2,-b],[a,0],[a/2,b],[-a/2,b]]);
          } else polygon(ctx,[[-a,0],[0,-b],[a,0],[0,b]]);
          ctx.clip();
        }
        ctx.drawImage(tex,x,y,cw,ch,-cw/2,-ch/2,cw+.45,ch+.45);
        ctx.restore();
      }
    }
  }
}

function panel(ctx, img, w, h, p) {
  if (!img || p.alpha === 0) return;
  ctx.save();
  ctx.translate(w/2 + p.x*w, h/2 + p.y*h);
  ctx.rotate(p.angle ?? 0);
  const scale = p.scale ?? 1;
  ctx.transform((p.sx ?? 1) * scale, p.shearY ?? 0, p.shearX ?? 0, (p.sy ?? 1) * scale, 0, 0);
  ctx.globalAlpha = clamp(p.alpha ?? 1);
  ctx.drawImage(img, -w/2, -h/2, w, h);
  ctx.restore();
}

function movingPanels(frame, t, effect) {
  const {ctx, w, h, incoming, outgoing} = frame;
  const [dx, dy] = directionVector(effect.direction ?? "left");
  const {kind, option} = effect;
  const foreground = incoming.foreground && outgoing.foreground;
  const old = foreground ? outgoing.foreground : outgoing.image;
  const next = foreground ? incoming.foreground : incoming.image;
  if (foreground) {
    image(ctx, outgoing.background, w, h);
    image(ctx, incoming.background, w, h, t);
  }
  const a = { x: 0, y: 0 };
  const b = { x: 0, y: 0 };
  const arc = Math.sin(Math.PI*t);
  switch (kind) {
    case "pan":
      Object.assign(a, {x: dx*t, y: dy*t});
      Object.assign(b, {x: -dx*(1-t), y: -dy*(1-t)});
      break;
    case "conveyor":
      Object.assign(a, {x: dx*t*.85, scale: 1-t*.4, shearY: dx*arc*.26, alpha: 1-t});
      Object.assign(b, {x: -dx*(1-t), scale: .6+t*.4, shearY: -dx*arc*.26});
      break;
    case "ferris-wheel":
      Object.assign(a, {x: dx*t, y: -arc*.42, angle: dx*t*.9, alpha: 1-t});
      Object.assign(b, {x: -dx*(1-t), y: arc*.42, angle: -dx*(1-t)*.9});
      break;
    case "gallery":
      Object.assign(a, {x: dx*t*.8, scale: 1-.43*t, y: arc*.08, alpha: 1-t});
      Object.assign(b, {x: -dx*(1-t)*.8, scale: .57+.43*t, y: arc*.08});
      break;
    case "prism": {
      const inward = option?.includes("inverted") || option === "inverted";
      const face = inward ? -.17 : .17;
      Object.assign(a, {x: dx*t*.57, y: dy*t*.57, sx: dx ? 1-t : 1, sy: dy ? 1-t : 1, shearY: dx*arc*face, shearX: dy*arc*face});
      Object.assign(b, {x: -dx*(1-t)*.57, y: -dy*(1-t)*.57, sx: dx ? t : 1, sy: dy ? t : 1, shearY: -dx*arc*face, shearX: -dy*arc*face});
      break;
    }
    case "flip":
      Object.assign(a, {sx: Math.max(0, Math.cos(t*Math.PI)), shearY: -dx*arc*.12, alpha: t < .5 ? 1 : 0});
      Object.assign(b, {sx: Math.max(0, -Math.cos(t*Math.PI)), shearY: dx*arc*.12, alpha: t >= .5 ? 1 : 0});
      break;
    case "switch":
      Object.assign(a, {x: dx*t*.95, sx: 1-.18*arc, sy: 1-.12*arc, shearY: dx*arc*.15});
      Object.assign(b, {x: -dx*(1-t)*.95, sx: 1-.18*arc, sy: 1-.12*arc, shearY: -dx*arc*.15});
      break;
    case "newsflash":
      Object.assign(b, {angle: 2*Math.PI*(1-t), scale: Math.max(.02,t)});
      break;
    default: {
      const outward = option?.startsWith("out");
      const bounce = option?.endsWith("bounce") ? Math.sin(Math.PI * t * 2)*arc*.15 : 0;
      const depth = kind === "fly-through" ? 2.2 : .85;
      if (outward) {
        panel(ctx,next,w,h,{x:0,y:0,scale:1+(1-t)*depth+bounce});
        panel(ctx,old,w,h,{x:0,y:0,scale:1-t,alpha:Math.min(1,1.5*(1-t))});
        return;
      }
      Object.assign(a, {scale: 1+t*depth, alpha: 1-t});
      Object.assign(b, {scale: Math.max(.02,t+bounce), alpha: Math.min(1,1.5*t)});
    }
  }
  panel(ctx, old, w, h, a);
  panel(ctx, next, w, h, b);
}

function smoothReveal({ctx,w,h,outgoing,incoming}, t, effect) {
  const black = effect.option === "through-black";
  image(ctx,outgoing.image,w,h,black ? Math.max(0,1-2*t) : 1);
  image(ctx,incoming.image,w,h,black ? Math.max(0,2*t-1) : t);
  const right = effect.direction === "right";
  const shadeFrom = right === (t < .5) ? 0 : w;
  const shade = ctx.createLinearGradient(shadeFrom,0,w-shadeFrom,0);
  shade.addColorStop(0,`rgba(0,0,0,${(black ? .6 : .25)*Math.sin(Math.PI*t)})`);
  shade.addColorStop(1,"transparent");
  ctx.fillStyle = shade;
  ctx.fillRect(0,0,w,h);
}

function fallOver({ctx,w,h,outgoing,incoming}, t, effect) {
  image(ctx,incoming.image,w,h);
  const direction = effect.direction === "right" ? 1 : -1;
  const tilt = Math.cos(t*Math.PI/2);
  const projected = {
    x:direction*.07*t, y:.55*t,
    sx:1.04-.24*t, sy:tilt, shearX:direction*.21*t,
  };
  panel(ctx,outgoing.image,w,h,projected);
}

function screenPulse({ctx, w, h, outgoing, incoming}, t, effect) {
  if (effect.kind === "prestige") {
    image(ctx, outgoing.image, w, h, 1-t);
    panel(ctx, incoming.image, w, h, {x:0,y:0,scale:1+Math.sin(t*Math.PI)*.1, alpha:t});
    const light = ctx.createLinearGradient(w*(t-.4), 0, w*(t+.4), h);
    light.addColorStop(0, "transparent");
    light.addColorStop(.5, `rgba(255,207,108,${.48*Math.sin(Math.PI*t)})`);
    light.addColorStop(1, "transparent");
    ctx.fillStyle = light;
  } else {
    image(ctx, t < .5 ? outgoing.image : incoming.image, w, h);
    const pulse = Math.sin(Math.PI*t**.65)**.65;
    ctx.fillStyle = `rgba(255,255,255,${pulse})`;
  }
  ctx.fillRect(0, 0, w, h);
}

function ripple({ctx, w, h, incoming, buffer}, t, effect) {
  const [dx,dy] = directionVector(effect.direction);
  const x = w*(1-dx)/2;
  const y = h*(1-dy)/2;
  const feather = Math.min(w,h)*.14;
  const reach = Math.hypot(Math.max(x,w-x),Math.max(y,h-y));
  const radius = (reach+2*feather)*t-feather;
  const inner = Math.max(0,radius-feather);
  const outer = Math.max(inner+.001,radius+feather);
  const layer = buffer.getContext("2d");
  layer.clearRect(0,0,w,h);
  layer.drawImage(incoming.image,0,0,w,h);
  const mask = layer.createRadialGradient(x,y,inner,x,y,outer);
  mask.addColorStop(0,"#000");
  mask.addColorStop(1,"transparent");
  layer.globalCompositeOperation = "destination-in";
  layer.fillStyle = mask;
  layer.fillRect(0,0,w,h);
  layer.globalCompositeOperation = "source-over";
  ctx.drawImage(buffer,0,0,w,h);

  const strength = .16*Math.sin(Math.PI*t);
  for (const [index, distance] of [.5,1.8,3].entries()) {
    const ring = radius-feather*distance;
    if (ring <= 0) continue;
    ctx.beginPath();
    ctx.arc(x,y,ring,0,2*Math.PI);
    ctx.strokeStyle = `rgba(0,0,0,${strength/(index+1)})`;
    ctx.lineWidth = feather*.25;
    ctx.stroke();
  }
}

function curl(frame, t, effect) {
  const {ctx, w, h, outgoing, incoming} = frame;
  const mirrored = effect.direction === "right";
  const doubled = effect.option === "double";
  const radius = w * .115 * Math.sin(Math.PI*t)**.35;
  const edge = w*(1-t) - radius*t;
  image(ctx, incoming.image, w, h);

  const shadeFrom = mirrored ? w-edge : edge;
  const shadeTo = shadeFrom + (mirrored ? -1 : 1)*radius*1.6;
  if (shadeFrom !== shadeTo) {
    const shadow = ctx.createLinearGradient(shadeFrom, 0, shadeTo, 0);
    shadow.addColorStop(0, `rgba(22,28,37,${.24*Math.sin(Math.PI*t)})`);
    shadow.addColorStop(1, "transparent");
    ctx.fillStyle = shadow;
    ctx.fillRect(Math.min(shadeFrom,shadeTo), 0, Math.abs(shadeTo-shadeFrom), h);
  }

  const flat = clamp(edge/w)*w;
  if (flat > 0) {
    const x = mirrored ? w-flat : 0;
    ctx.drawImage(outgoing.image, x, 0, flat, h, x, 0, flat, h);
  }
  if (radius < .01) return;

  const sections = 56;
  const step = Math.PI/sections;
  function fold(start, r, secondSheet) {
    for (let i = 0; i < sections; i++) {
      const angle = i*step;
      const toAngle = angle + step;
      const source = start + r*angle;
      if (source < 0 || source >= w) continue;
      const width = Math.min(r*step, w-source);
      const projected = start + r*Math.sin(angle);
      const projectedEnd = start + r*Math.sin(toAngle);
      const stripWidth = Math.max(.6, Math.abs(projectedEnd-projected));
      const stripLeft = Math.min(projected,projectedEnd);
      const x = mirrored ? w-stripLeft-stripWidth : stripLeft;
      const srcX = mirrored ? w-source-width : source;
      const depth = 1-Math.cos(angle);
      const y = h * depth * .045;
      const height = h - y * 2;
      ctx.drawImage(outgoing.image, srcX, 0, width, h, x, y, stripWidth+.65, height);
      const shade = (.3 + (secondSheet ? .12 : 0))*Math.sin(angle);
      ctx.fillStyle = `rgba(0,0,0,${shade})`;
      ctx.fillRect(x, y, stripWidth+.55, height);
    }
  }
  if (doubled) fold(edge + radius*.62,radius*.78,true);
  fold(edge,radius,false);
}

function peelOff({ctx,w,h,outgoing,incoming}, t, effect) {
  image(ctx,incoming.image,w,h);
  const edge = 2-2*t;
  const mirrored = effect.direction === "right";
  const sx = (x) => mirrored ? w-x : x;
  ctx.save();
  ctx.beginPath();
  polygon(ctx,[[sx(0),0],[sx(w*edge),0],[sx(0),h*edge]]);
  ctx.clip();
  image(ctx,outgoing.image,w,h);
  const shade = ctx.createLinearGradient(sx(w*(edge-.22)/2),h*(edge-.22)/2,sx(w*edge/2),h*edge/2);
  shade.addColorStop(0,"transparent");
  shade.addColorStop(.83,"rgba(0,0,0,.46)");
  shade.addColorStop(1,"rgba(235,231,221,.72)");
  ctx.fillStyle = shade;
  ctx.fillRect(0,0,w,h);
  ctx.restore();
}

function fabric({ctx,w,h,outgoing,incoming}, t, effect) {
  const curtains = effect.kind === "curtains";
  const drape = effect.kind === "drape";
  const [direction] = directionVector(effect.direction ?? "left");
  image(ctx,drape ? outgoing.image : incoming.image,w,h);
  const tex = drape ? incoming.image : outgoing.image;
  const travel = drape ? 1-t : t;
  const divisions = 64;
  const width = w/divisions;
  for (let i = 0; i < divisions; i++) {
    const x = i*width;
    const side = curtains ? (i < divisions/2 ? -1 : 1) : drape ? -direction : direction;
    const position = i/(divisions-1);
    const bump = Math.sin(position*(curtains ? 48 : 19)+travel*7);
    const folds = .008*bump*travel*Math.sin(Math.PI*travel);
    const shift = side*w*(travel*(curtains ? .54 : 1.04)+folds);
    const shear = side*w/h*Math.sin(Math.PI*travel)*(curtains ? .28 : .14);
    const height = 1-Math.abs(bump)*Math.sin(Math.PI*travel)*(curtains ? .04 : .1);
    ctx.save();
    ctx.transform(1,0,shear,height,x+shift,0);
    ctx.drawImage(tex,x,0,width,h,0,0,width+1,h);
    ctx.fillStyle = `rgba(0,0,0,${(.16+.13*bump)*Math.sin(Math.PI*travel)})`;
    ctx.fillRect(0,0,width+1,h);
    ctx.restore();
  }
}

function paintTriangle(ctx, img, source, target, shade) {
  const [[x0,y0],[x1,y1],[x2,y2]] = source;
  const [[u0,v0],[u1,v1],[u2,v2]] = target;
  const dx = x1-x0, dy = y1-y0;
  const ex = x2-x0, ey = y2-y0;
  const det = dx*ey-dy*ex;
  const a = ((u1-u0)*ey-(u2-u0)*dy)/det;
  const b = ((v1-v0)*ey-(v2-v0)*dy)/det;
  const c = ((u2-u0)*dx-(u1-u0)*ex)/det;
  const d = ((v2-v0)*dx-(v1-v0)*ex)/det;
  ctx.save();
  ctx.beginPath();
  polygon(ctx,target);
  ctx.clip();
  ctx.save();
  ctx.transform(a,b,c,d,u0-a*x0-c*y0,v0-b*x0-d*y0);
  ctx.drawImage(img,0,0);
  ctx.restore();
  ctx.fillStyle = `rgba(0,0,0,${shade})`;
  ctx.fill();
  ctx.restore();
}

function foldedPaper({ctx,w,h,outgoing,incoming}, t, effect) {
  image(ctx,incoming.image,w,h);
  const airplane = effect.kind === "airplane";
  const dir = effect.direction === "right" ? 1 : -1;
  const fold = ease(clamp(t*2.4));
  const fly = ease(clamp((t-.26)*1.35));
  const perimeter = [[0,0],[.55,0],[1,0],[1,1],[.45,1],[0,1]];
  const silhouette = airplane
    ? [[-.33,-.31],[.35,-.14],[.04,.04],[-.04,.29],[-.14,.11],[-.35,.21]]
    : [[-.26,-.08],[-.13,-.46],[.12,-.02],[.37,-.17],[.13,.28],[-.24,.18]];
  const source = [...perimeter,[.5,.5]].map(([x,y]) => [x*w,y*h]);
  const target = [...silhouette,[-.03,.03]].map(([x,y],i) => {
    const [sx,sy] = source[i];
    return [mix(sx,w*(.5+dir*x),fold)+dir*w*.92*fly,mix(sy,h*(.5+y),fold)-h*.23*fly];
  });
  for (let i = 0; i < perimeter.length; i++) {
    const j = (i+1)%perimeter.length;
    paintTriangle(ctx,outgoing.image,[source[i],source[j],source[6]],[target[i],target[j],target[6]],(i%3)*.14*fold);
  }
}

function fracture({ctx,w,h,outgoing,incoming}, t) {
  image(ctx,incoming.image,w,h);
  const cx = w*.48, cy = h*.53;
  const reach = Math.hypot(w,h);
  const count = 28;
  const rim = Array.from({length:count},(_,i) => {
    const angle = (i+noise(i)*.6)*2*Math.PI/count;
    return [cx+Math.cos(angle)*reach,cy+Math.sin(angle)*reach];
  });
  for (const [i, a] of rim.entries()) {
    const b = rim[(i+1)%count];
    const q = clamp(t*(1+noise(i+57)*.7));
    const dx = ((a[0]+b[0])/2-cx)*q*q*.62;
    const dy = ((a[1]+b[1])/2-cy)*q*q*.62;
    ctx.save();
    ctx.translate(cx+dx,cy+dy);
    ctx.rotate(q*(noise(i+9)-.5)*2);
    ctx.scale(1-q*.7,1-q*.7);
    ctx.translate(-cx,-cy);
    ctx.globalAlpha = 1-q*q;
    ctx.beginPath();
    polygon(ctx,[[cx,cy],a,b]);
    ctx.clip();
    ctx.drawImage(outgoing.image,0,0,w,h);
    ctx.restore();
  }
}

function shred({ctx,w,h,outgoing,incoming}, t, effect) {
  const strips = effect.option?.startsWith("strips");
  const inward = effect.option?.endsWith("-in") ? -1 : 1;
  const cols = strips ? 23 : 46;
  const rows = strips ? 1 : 26;
  const cw = w/cols, ch = h/rows;
  const incomingPhase = t > .62;
  const tex = incomingPhase ? incoming.image : outgoing.image;
  const amount = incomingPhase ? (1-t)/.38 : t/.62;
  for (let i = 0; i < cols*rows; i++) {
    const x = i%cols*cw, y = Math.floor(i/cols)*ch;
    const q = clamp(amount*(1+noise(i)*.25));
    const tx = (noise(i+20)-.5)*q*w*(strips ? .12 : .35);
    const ty = (noise(i+40)-.5)*q*h*(strips ? 1.6 : .5);
    const angle = q*(noise(i+60)-.5)*(strips ? .35 : 2);
    ctx.save();
    ctx.translate(x+cw/2+inward*tx,y+ch/2+ty);
    ctx.rotate(angle*inward);
    ctx.scale(1-q*.86,1-q*.55);
    ctx.globalAlpha = 1-q*.66;
    ctx.drawImage(tex,x,y,cw,ch,-cw/2,-ch/2,cw+.2,ch+.2);
    ctx.restore();
  }
}

function crush({ctx,w,h,outgoing,incoming}, t) {
  image(ctx,incoming.image,w,h);
  const cols = 12, rows = 8;
  const cw = w/cols, ch = h/rows;
  const q = ease(t);
  for (let i = 0; i < cols*rows; i++) {
    const x = i%cols*cw, y = Math.floor(i/cols)*ch;
    const s = 1-q*(.5+noise(i)*.35);
    ctx.save();
    ctx.translate(mix(x+cw/2,w/2,q),mix(y+ch/2,h*.58,q));
    ctx.rotate(q*(noise(i+40)-.5)*2.6);
    ctx.globalAlpha = 1-q*q;
    ctx.drawImage(outgoing.image,x,y,cw,ch,-cw*s/2,-ch*s/2,cw*s+.5,ch*s+.5);
    ctx.restore();
  }
}

function tokens(object, asWords) {
  if (!asWords) return object.clusters;
  const byWord = new Map();
  for (const {word, text, bounds} of object.clusters) {
    const token = byWord.get(word);
    if (!token) {
      byWord.set(word, {text, bounds: {...bounds}});
      continue;
    }
    const current = token.bounds;
    const x = Math.min(current.x,bounds.x);
    const y = Math.min(current.y,bounds.y);
    Object.assign(current,{ x, y, width: Math.max(current.x+current.width,bounds.x+bounds.width)-x, height: Math.max(current.y+current.height,bounds.y+bounds.height)-y });
    token.text += text;
  }
  return [...byWord.values()];
}

function pairsBy(outgoing, incoming, key) {
  const groups = new Map();
  for (const next of incoming) {
    const group = groups.get(next[key]) ?? [];
    group.push(next);
    groups.set(next[key], group);
  }
  const pairs = outgoing.map((old) => [old, groups.get(old[key])?.shift()]);
  for (const group of groups.values()) for (const next of group) pairs.push([null,next]);
  return pairs;
}

function interpolateRect(a,b,t) {
  return {x:mix(a.x,b.x,t),y:mix(a.y,b.y,t),width:mix(a.width,b.width,t),height:mix(a.height,b.height,t)};
}

function texture(ctx, img, src, dest, opacity) {
  if (src.width <= 0 || src.height <= 0 || opacity <= 0) return;
  ctx.save();
  ctx.globalAlpha = opacity;
  ctx.drawImage(img, src.x,src.y,src.width,src.height,dest.x,dest.y,dest.width,dest.height);
  ctx.restore();
}

function morphObject(frame, t, effect, old, next) {
  const {ctx,w,h} = frame;
  if (!old || !next) {
    image(ctx, (old ?? next).image, w, h, old ? 1-t : t);
    return;
  }
  if (effect.option === "objects" || !old.clusters.length || !next.clusters.length) {
    const b = interpolateRect(old.bounds,next.bounds,t);
    texture(ctx,old.image,old.bounds,b,1-t);
    texture(ctx,next.image,next.bounds,b,t);
    return;
  }
  const asWords = effect.option === "words";
  const pairs = pairsBy(tokens(old,asWords),tokens(next,asWords),"text");
  for (const [object, index, alpha] of [[old,0,1-t],[next,1,t]]) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(0,0,w,h);
    for (const pair of pairs) if (pair[0] && pair[1]) {
      const {x,y,width,height} = pair[index].bounds;
      ctx.rect(x,y,width,height);
    }
    ctx.clip("evenodd");
    image(ctx,object.image,w,h,alpha);
    ctx.restore();
  }
  for (const [a,b] of pairs) if (a && b) {
    const rect = interpolateRect(a.bounds,b.bounds,t);
    texture(ctx,old.image,a.bounds,rect,1-t);
    texture(ctx,next.image,b.bounds,rect,t);
  }
}

function morph(frame,t,effect) {
  const {ctx,w,h,outgoing,incoming,buffer} = frame;
  image(ctx,outgoing.background ?? outgoing.image,w,h);
  image(ctx,incoming.background ?? incoming.image,w,h,t);
  if (!buffer) return;
  const blend = buffer.getContext("2d");
  blend.globalCompositeOperation = "lighter";
  const blendedFrame = {...frame,ctx:blend};
  for (const [old,next] of frame.morphPairs) {
    if (old && next) {
      blend.clearRect(0,0,w,h);
      morphObject(blendedFrame,t,effect,old,next);
      ctx.drawImage(buffer,0,0,w,h);
    } else morphObject(frame,t,effect,old,next);
  }
}

const canvasEffects = {
  blinds: louvers, checkerboard: louvers, circle: geometric, dissolve: patterned, comb: patterned,
  diamond: geometric, newsflash: movingPanels, plus: geometric, "random-bars": patterned,
  strips: geometric, wedge: wheel, wheel, split: geometric, flash: screenPulse,
  vortex: mosaic, switch: movingPanels, flip: movingPanels, ripple, honeycomb: mosaic,
  prism: movingPanels, doors: openingPanels, window: openingPanels, "ferris-wheel": movingPanels,
  gallery: movingPanels, conveyor: movingPanels, pan: movingPanels, glitter: mosaic,
  warp: movingPanels, "fly-through": movingPanels, shred, "reveal-smooth": smoothReveal,
  "wheel-reverse": wheel, "fall-over": fallOver, drape: fabric, curtains: fabric,
  wind: fabric, prestige: screenPulse, fracture, crush, "peel-off": peelOff,
  "page-curl": curl, airplane: foldedPaper, origami: foldedPaper, morph,
};

const randomOptions = ["circle","dissolve","strips","wheel","ripple","shred","flash"];
const darkStage = new Set(["blinds","checkerboard","doors","flip","gallery","glitter",
  "honeycomb","prism","shred","switch","vortex","warp","fly-through"]);

export const effectKinds = Object.freeze([...cssEffects, ...Object.keys(canvasEffects), "random"]);

export function canvasFrame(canvas, outgoing, incoming, effect, seed = 0) {
  const w = incoming.image.naturalWidth;
  const h = incoming.image.naturalHeight;
  const scale = Math.min(1.75, 1920/Math.max(w,h));
  canvas.width = Math.max(1,Math.round(w*scale));
  canvas.height = Math.max(1,Math.round(h*scale));
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas 2D is unavailable");
  ctx.scale(canvas.width/w, canvas.height/h);
  const selected = effect.kind === "random"
    ? {...effect, kind:randomOptions[(seed >>> 0) % randomOptions.length]}
    : effect;
  const draw = canvasEffects[selected.kind];
  if (!draw) throw new Error(`Unrecognized Canvas transition ${selected.kind}`);
  const frame = {ctx,w,h,outgoing,incoming};
  if (draw === morph) frame.morphPairs = pairsBy(outgoing.objects,incoming.objects,"id");
  if (draw === ripple || frame.morphPairs?.length) {
    frame.buffer = document.createElement("canvas");
    frame.buffer.width = w;
    frame.buffer.height = h;
  }
  return (time) => {
    const t = clamp(time);
    const black = darkStage.has(selected.kind) || selected.option === "through-black";
    ctx.fillStyle = black ? "#000" : "#fff";
    ctx.fillRect(0,0,w,h);
    if (t === 0 || t === 1) {
      image(ctx,t === 0 ? outgoing.image : incoming.image,w,h);
      return;
    }
    if ([geometric, patterned, wheel, ripple].includes(draw)) image(ctx,outgoing.image,w,h);
    draw(frame,ease(t),selected);
  };
}
