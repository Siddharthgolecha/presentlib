import { artworkMode, canvasFrame, cssEffects, directionVector, svgMorphFrame } from "./effects.mjs";
import { ObjectPlayer } from "./object-player.mjs";
import { PresentationAudio } from "./audio.mjs";
import { svgElement } from "./object-effects.mjs";

const DEFAULT_ADVANCE = {onClick:true, afterMs:null};
const MAX_TIMER_MS = 2_147_483_647;

function decode(svg) {
  if (!svg) return Promise.resolve(null);
  const image = new Image();
  image.alt = "";
  image.draggable = false;
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  return image.decode().then(() => image);
}

async function decodeArtwork(artwork) {
  const [image, background, foreground, objects] = await Promise.all([
    decode(artwork.svg),
    decode(artwork.background),
    decode(artwork.foreground),
    Promise.all(artwork.objects.map(async (object) => ({...object, image:await decode(object.svg)}))),
  ]);
  return {image,background,foreground,objects};
}

function wrapper(node, incoming) {
  const layer = document.createElement("div");
  layer.className = "pl-layer";
  if (!incoming) {
    layer.setAttribute("aria-hidden", "true");
    layer.inert = true;
  }
  layer.append(node);
  return layer;
}

function cssMotion(previous, next, effect) {
  const [x, y] = directionVector(effect.direction ?? "left");
  for (const layer of [previous,next]) {
    layer.style.setProperty("--pl-duration", `${effect.durationMs}ms`);
    layer.style.setProperty("--pl-x", `${-x*100}%`);
    layer.style.setProperty("--pl-y", `${-y*100}%`);
  }
  const classes = (node, kind) => node.classList.add("pl-running", `pl-${kind}`);
  switch (effect.kind) {
    case "fade":
      if (effect.option === "through-black") {
        classes(previous,"fade-old-black");
        classes(next,"fade-new-black");
      } else classes(next,"fade-in");
      break;
    case "cut":
      if (effect.option === "through-black") {
        classes(previous,"cut-old-black");
        classes(next,"cut-new-black");
      }
      break;
    case "push":
      classes(previous,"slide-out");
      classes(next,"slide-in");
      break;
    case "cover": classes(next,"slide-in"); break;
    case "reveal":
      previous.style.zIndex = "1";
      classes(previous,"slide-out");
      break;
    case "wipe": {
      const gradient = y === 1 ? "to bottom" : y === -1 ? "to top" : x === 1 ? "to right" : "to left";
      const beginning = x > 0 || y > 0 ? "100%" : "0%";
      const ending = beginning === "100%" ? "0%" : "100%";
      next.style.setProperty("--pl-wipe-direction", gradient);
      next.style.setProperty("--pl-wipe-size", y ? "100% 240%" : "240% 100%");
      next.style.setProperty("--pl-wipe-start", y ? `0 ${beginning}` : `${beginning} 0`);
      next.style.setProperty("--pl-wipe-end", y ? `0 ${ending}` : `${ending} 0`);
      classes(next,"wipe-in");
      break;
    }
    case "zoom":
      if (effect.option === "out") classes(next,"zoom-out");
      else {
        previous.style.zIndex = "1";
        classes(previous,"zoom-in");
      }
      break;
  }
  return Promise.allSettled([...previous.getAnimations(), ...next.getAnimations()].map((animation) => animation.finished));
}

function animateFrames(draw, duration, signal) {
  draw(0);
  return new Promise((resolve, reject) => {
    let raf = 0;
    let start;
    const stop = () => {
      cancelAnimationFrame(raf);
      signal.removeEventListener("abort", stop);
      resolve();
    };
    signal.addEventListener("abort", stop, {once:true});
    const frame = (now) => {
      start ??= now;
      const time = Math.min(1,(now-start)/duration);
      try {
        draw(time);
      } catch (error) {
        signal.removeEventListener("abort",stop);
        reject(error);
        return;
      }
      if (time < 1) raf = requestAnimationFrame(frame);
      else stop();
    };
    raf = requestAnimationFrame(frame);
  });
}

export class SlidePlayer {
  constructor(stage, callbacks) {
    this.stage = stage;
    this.callbacks = callbacks;
    this.audio = new PresentationAudio(stage, callbacks.onError);
    this.revision = null;
    this.count = 0;
    this.phase = null;
    this.index = null;
    this.target = null;
    this.timer = null;
    this.deadline = null;
    this.remaining = null;
    this.cache = new Map();
    this.restingArtwork = null;
    this.objects = null;
    this.backTarget = null;
    this.seed = (Math.random() * 0x100000000) >>> 0;
    this.visibility = () => this.visibilityChanged();
  }

  setDeck(revision, count) {
    if (this.revision === revision && this.count === count) return;
    this.stop();
    this.revision = revision;
    this.count = count;
  }

  stop() {
    this.cancel();
    this.audio.stop();
    this.objects?.stop();
    this.objects = null;
    this.backTarget = null;
    this.cache.clear();
    this.restingArtwork = null;
    this.index = null;
    this.target = null;
    this.stage.classList.remove("pl-stage", "pl-playing");
    this.stage.style.removeProperty("background");
    document.removeEventListener("visibilitychange",this.visibility);
  }

  cancel() {
    this.phase?.abort();
    this.phase = null;
    this.stage.getAnimations?.({subtree:true}).forEach((animation) => animation.cancel());
    clearTimeout(this.timer);
    this.timer = null;
    this.remaining = null;
    this.deadline = null;
  }

  effect(index) {
    return this.callbacks.settings(index)?.effect ?? null;
  }

  restingMode(index) {
    const next = this.sequential(index,1);
    return artworkMode(this.effect(index)) ?? (next === null ? null : artworkMode(this.effect(next))) ?? null;
  }

  sequential(index,direction) {
    if (this.callbacks.sequential) return this.callbacks.sequential(index,direction);
    const next = index + direction;
    return next >= 0 && next < this.count ? next : null;
  }

  async artwork(index, mode) {
    if (!mode) return null;
    const key = `${index}/${mode}`;
    if (!this.cache.has(key)) {
      if (this.cache.size >= 4) this.cache.delete(this.cache.keys().next().value);
      const promise = this.callbacks.prepare(this.revision,index,mode)
        .then((artwork) => mode === "animation" || !artwork ? artwork : decodeArtwork(artwork));
      this.cache.set(key,promise);
      promise.catch(() => { if (this.cache.get(key) === promise) this.cache.delete(key); });
    }
    return this.cache.get(key);
  }

  settledLayer(index, artwork, scene) {
    const layer = document.createElement("div");
    layer.className = "pl-finish";
    layer.append(scene ?? this.callbacks.layer(index));
    if (artwork) {
      const poster = artwork.image;
      poster.className = "pl-poster";
      layer.append(poster);
    }
    const links = this.callbacks.links?.(index) ?? [];
    if (links.length) {
      for (const anchor of layer.querySelectorAll('svg a[href^="#"]')) anchor.setAttribute("tabindex", "-1");
    }
    for (const {target,bounds} of links) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "pl-slide-link";
      button.setAttribute("aria-label", `Go to slide ${target+1}`);
      button.style.left = `${bounds.x*100}%`;
      button.style.top = `${bounds.y*100}%`;
      button.style.width = `${bounds.width*100}%`;
      button.style.height = `${bounds.height*100}%`;
      button.onclick = () => {
        if (this.index === index && this.target === index && target !== index) this.callbacks.advance(target);
      };
      layer.append(button);
    }
    return layer;
  }

  cssLayer(index, artwork) {
    if (artwork) return artwork.image.cloneNode();
    return this.callbacks.layer(index);
  }

  async show(index, forward = false) {
    if (index < 0 || index >= this.count || index === this.target) return;
    const outgoing = this.objects;
    this.objects?.stop();
    this.objects = null;
    this.cancel();
    const controller = new AbortController();
    this.phase = controller;
    const signal = controller.signal;
    const previous = this.index;
    if (previous !== null && this.stage.classList.contains("pl-playing")) {
      this.stage.replaceChildren(this.settledLayer(previous,this.restingArtwork));
      this.stage.classList.remove("pl-playing");
      this.stage.style.removeProperty("background");
    }
    this.audio.move(index);
    this.target = index;
    const effect = this.effect(index);
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const animating = forward && previous !== null && effect?.durationMs > 0 && !reduced;
    const mode = animating ? artworkMode(effect) : null;
    const complete = this.backTarget === index;
    this.backTarget = null;
    let incoming = null;
    let objectPlayback = null;
    let audio = null;
    this.stage.classList.add("pl-stage");
    document.addEventListener("visibilitychange",this.visibility);
    const report = (error) => {
      if (!signal.aborted) this.callbacks.onError?.(error);
    };
    try {
      const settings = this.callbacks.settings(index);
      const [animation, soundArtwork] = await Promise.all([
        settings?.hasAnimations
          ? this.artwork(index,"animation").catch((error) => { report(error); return null; })
          : null,
        settings?.hasAudio
          ? this.callbacks.prepare(this.revision,index,"audio").catch((error) => { report(error); return null; })
          : null,
      ]);
      if (signal.aborted) return;
      audio = soundArtwork?.audio;
      this.audio.prepare(audio);
      if (animation?.animation) {
        objectPlayback = new ObjectPlayer(animation,reduced,source => this.audio.playCue(source));
      } else {
        incoming = await this.artwork(index,mode ?? this.restingMode(index));
      }
      if (signal.aborted) return;
      const [from,to] = animating ? await Promise.all([
        outgoing ? decodeArtwork(outgoing.transitionArtwork(mode))
          : this.artwork(previous,mode ?? this.restingMode(previous)),
        objectPlayback ? decodeArtwork(objectPlayback.transitionArtwork(mode)) : incoming,
      ]) : [null,incoming];
      if (signal.aborted) return;
      this.audio.playCue(audio?.transition);
      if (animating && mode === "morph") {
        const scene = svgElement("svg");
        scene.classList.add("pl-morph");
        scene.setAttribute("aria-hidden","true");
        this.stage.replaceChildren(scene);
        this.stage.classList.add("pl-playing");
        await animateFrames(svgMorphFrame(scene,from,to,effect.option),effect.durationMs,signal);
      } else if (animating && mode) {
        const canvas = document.createElement("canvas");
        canvas.className = "pl-canvas";
        canvas.setAttribute("aria-hidden","true");
        const paint = canvasFrame(canvas,from,to,effect,this.seed++);
        const finished = animateFrames(paint,effect.durationMs,signal);
        this.stage.replaceChildren(canvas);
        this.stage.classList.add("pl-playing");
        await finished;
      } else if (animating && cssEffects.has(effect.kind)) {
        const old = wrapper(this.cssLayer(previous,from),false);
        const next = wrapper(this.cssLayer(index,to),true);
        this.stage.style.background = effect.option === "through-black" ? "#000" : "#fff";
        this.stage.classList.add("pl-playing");
        this.stage.replaceChildren(old,next);
        await cssMotion(old,next,effect);
      }
    } catch (error) {
      report(error);
    }
    if (signal.aborted) return;
    this.stage.replaceChildren(this.settledLayer(index,incoming,objectPlayback?.root));
    this.stage.classList.remove("pl-playing");
    this.stage.style.removeProperty("background");
    this.index = index;
    this.restingArtwork = incoming;
    this.objects = objectPlayback;
    this.remaining = (this.callbacks.settings(index)?.advance ?? DEFAULT_ADVANCE).afterMs;
    this.armTimer();
    this.audio.startMusic(index,audio?.background);
    this.audio.updateControl();
    objectPlayback?.initial(complete);
    const next = this.sequential(index,1);
    if (next !== null) {
      const nextMode = this.restingMode(next);
      if (nextMode) void this.artwork(next,nextMode).catch(() => {});
      const mode = artworkMode(this.effect(next));
      if (mode) void this.artwork(index,mode).catch(() => {});
    }
  }

  click(event) {
    if (event.defaultPrevented || event.target?.closest?.("a, button, input, audio, video") || this.index === null || this.index !== this.target) return;
    this.forward(event);
  }

  forward(event) {
    if (this.index === null || this.index !== this.target) return;
    if (this.objects?.forward(event)) {
      event?.preventDefault?.();
      return;
    }
    const advance = this.callbacks.settings(this.index)?.advance ?? DEFAULT_ADVANCE;
    const next = this.sequential(this.index,1);
    if ((!event || advance.onClick) && next !== null) this.callbacks.advance(next);
  }

  backward() {
    if (this.index === null || this.index !== this.target) return;
    if (this.objects?.backward()) {
      this.audio.stopCues();
      return;
    }
    const previous = this.sequential(this.index,-1);
    if (previous !== null) {
      this.backTarget = previous;
      this.callbacks.backward?.(this.backTarget);
    }
  }

  armTimer() {
    if (this.remaining === null || this.index === null || this.sequential(this.index,1) === null || document.hidden) return;
    clearTimeout(this.timer);
    const wait = Math.min(this.remaining,MAX_TIMER_MS);
    this.deadline = performance.now() + this.remaining;
    this.timer = setTimeout(() => {
      this.remaining = Math.max(0,this.deadline - performance.now());
      if (wait < MAX_TIMER_MS || this.remaining === 0) {
        this.remaining = null;
        const next = this.sequential(this.index,1);
        if (next !== null) this.callbacks.advance(next);
      } else this.armTimer();
    },wait);
  }

  visibilityChanged() {
    this.objects?.visibility(document.hidden);
    this.audio.visibility(document.hidden);
    if (document.hidden) {
      if (this.timer !== null && this.deadline !== null) {
        this.remaining = Math.max(0,this.deadline - performance.now());
        clearTimeout(this.timer);
        this.timer = null;
      }
    } else this.armTimer();
  }
}
