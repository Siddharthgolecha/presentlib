import { neutral, sampler, svgElement } from "./object-effects.mjs";
import { ObjectScene, snapshotArtwork } from "./object-scene.mjs";

const MAX_HISTORY_STATES = 65536;
const presetKey = (step) => step.effect+(step.direction ? "/"+step.direction : "")+(step.option ? "#"+step.option : "");

// Samples are relative to the effect's starting state. Preserve channels owned by
// other effects in the same block, such as a fade running alongside a scale.
function compose(state, base, model) {
  const combined = {...state, paint:{...state.paint}};
  for (const key of ["hidden","hideOnNext","clip","opacity"]) {
    if (model[key] !== base[key]) combined[key] = model[key];
  }
  for (const key of ["x","y","rotation","shear"]) {
    if (model[key] !== base[key]) {
      combined[key] += model[key]-base[key];
      combined.pivot = model.pivot;
    }
  }
  for (const key of ["sx","sy"]) {
    if (model[key] !== base[key]) {
      combined[key] *= model[key]/Math.max(0.001,base[key]);
      combined.pivot = model.pivot;
    }
  }
  for (const [key,value] of Object.entries(model.paint)) {
    if (value !== base.paint[key]) combined.paint[key] = value;
  }
  return combined;
}

function enclosingBox(boxes) {
  const box = {...boxes[0]};
  for (const next of boxes.slice(1)) {
    const right = Math.max(box.x+box.width,next.x+next.width);
    const bottom = Math.max(box.y+box.height,next.y+next.height);
    box.x = Math.min(box.x,next.x);
    box.y = Math.min(box.y,next.y);
    box.width = right-box.x;
    box.height = bottom-box.y;
  }
  return box;
}

export class ObjectPlayer {
  constructor(artwork, reduced, onCue) {
    this.onCue = onCue;
    this.artwork = artwork.animation;
    this.timeline = this.artwork.timeline;
    this.scene = new ObjectScene(artwork.svg, this.timeline.targets);
    this.reduced = reduced;
    this.states = new Map();
    this.blocks = new Map();
    this.history = [];
    this.interactive = new Map();
    this.nextGroup = 0;
    this.frame = null;
    this.loop = null;
    this.media = new Map();
    this.repeats = new Map();
    const seen = new Set();
    for (const effect of [
      ...this.timeline.entry, ...this.timeline.clicks.flat(),
      ...this.timeline.interactive.flatMap((group) => group.effects),
    ]) {
      const spec = this.artwork.presets[presetKey(effect.authored)];
      for (const group of this.scene.unitsFor(effect)) {
        for (const unit of group) {
          if (!seen.has(unit) && spec?.class === "entr") {
            this.states.set(unit,{...neutral(),hidden:true});
            unit.node.setAttribute("visibility","hidden");
          }
          if (spec?.class === "entr" || spec?.class === "exit") seen.add(unit);
        }
      }
    }
    if (this.scene.units.size * this.timeline.clicks.length > MAX_HISTORY_STATES) {
      throw new Error("Animation exceeds the playback history limit");
    }
  }

  get root() {
    return this.scene.root;
  }

  snapshot() {
    return new Map([...this.states].map(([key,state]) => [key,{...state,paint:{...state.paint}}]));
  }

  restore(snapshot) {
    this.states = snapshot;
    this.scene.restore(snapshot);
  }

  initial(completed = false) {
    this.scene.measure();
    if (completed) {
      this.restore(this.snapshot());
      this.finishGroup(this.timeline.entry);
      for (const effects of this.timeline.clicks) {
        this.history.push(this.snapshot());
        this.finishGroup(effects);
      }
      this.nextGroup = this.timeline.clicks.length;
    } else this.run(this.timeline.entry);
    for (const [target, asset] of Object.entries(this.artwork.media ?? {})) {
      if (asset.autoplay && !this.media.has(Number(target))) this.mediaCommand(Number(target), "media-play");
    }
  }

  mediaCommand(target, command) {
    let item = this.media.get(target);
    if (!item) {
      const asset = this.artwork.media?.[target];
      const shape = this.scene.targets.get(target);
      if (!asset || !shape || (asset.kind !== "audio" && asset.kind !== "video")) return;
      const node = document.createElement(asset.kind);
      const urls = [];
      const makeUrl = (data,mime) => {
        const bytes = Uint8Array.from(atob(data), (byte) => byte.charCodeAt(0));
        const url = URL.createObjectURL(new Blob([bytes], {type:mime}));
        urls.push(url);
        return url;
      };
      const url = makeUrl(asset.data,asset.mime);
      node.src = url;
      node.preload = "metadata";
      node.loop = asset.loopPlayback;
      node.muted = asset.muted;
      node.playsInline = true;
      for (const track of asset.tracks ?? []) {
        const caption = document.createElement("track");
        caption.kind = track.kind;
        caption.label = track.label;
        if (track.language) caption.srclang = track.language;
        caption.default = track.default;
        caption.src = makeUrl(track.data,"text/vtt");
        node.append(caption);
        node.controls = true;
      }
      const frame = svgElement("foreignObject");
      const bounds = this.timeline.targets[target];
      for (const key of ["x","y","width","height"]) frame.setAttribute(key,bounds[key]);
      frame.setAttribute("class","pl-object-media");
      frame.append(node);
      shape.append(frame);
      item = {node,urls,frame};
      this.media.set(target,item);
    }
    if (command === "media-pause") {
      if (item.node.paused) this.startMedia(item);
      else item.node.pause();
    } else if (command === "media-stop") {
      item.node.pause();
      item.node.currentTime = 0;
    } else {
      item.node.currentTime = 0;
      this.startMedia(item);
    }
  }

  startMedia(item) {
    item.node.play().catch(() => {
      item.node.controls = true;
      item.frame.classList.add("pl-media-gesture");
    });
  }

  compile(effects) {
    if (this.blocks.has(effects)) return this.blocks.get(effects);
    const list = [];
    let offset = 0, blockEnd = 0;
    effects.forEach((effect,index) => {
      const spec = this.artwork.presets[presetKey(effect.authored)];
      if (!spec) return;
      if (index && effect.authored.trigger === "after-previous") offset = blockEnd;
      const groups = this.scene.unitsFor(effect);
      let stagger = 0;
      let cue = effect.authored.sound;
      for (const group of groups) {
        const bounds = enclosingBox(group.map((unit) => unit.bounds));
        let duration = 0;
        for (const unit of group) {
          const sample = sampler(spec,effect.authored,bounds,this.artwork,effect.target);
          const start = offset+stagger+(effect.authored.delayMs ?? 0);
          list.push({
            unit,sample,start,step:effect.authored,target:effect.target,media:spec.class === "mediacall",cue,
          });
          cue = null;
          duration = Math.max(sample.duration,duration);
          blockEnd = Math.max(blockEnd,start+sample.duration);
        }
        stagger += ["word","character"].includes(effect.authored.build) ? duration*0.1 : duration;
      }
    });
    const block = {steps:list,duration:blockEnd};
    this.blocks.set(effects,block);
    return block;
  }

  sample(block, moment, done, playMedia = true, handoff = false) {
    block.baseline ??= new Map();
    const sampled = new Map(block.baseline);
    for (const step of block.steps) {
      if (moment < step.start) continue;
      if (step.cue && !step.cuePlayed && playMedia && !handoff) {
        step.cuePlayed = true;
        this.onCue?.(step.cue);
      }
      const {unit} = step;
      if (!block.baseline.has(unit)) block.baseline.set(unit,this.states.get(unit) ?? neutral());
      const state = sampled.get(unit) ?? block.baseline.get(unit);
      step.base ??= state;
      if (handoff && step.sample.forever && step.step.repeatUntil !== "next-click") {
        this.repeats.set(step, {step:{...step}, start:performance.now()-moment});
        continue;
      }
      if (step.media) {
        if (playMedia && !step.committed) this.mediaCommand(step.target,step.step.effect);
        step.committed = true;
        continue;
      }
      const time = moment-step.start;
      const end = done || (!step.sample.forever && time >= step.sample.duration);
      const model = step.sample.sample(time,step.base,end);
      sampled.set(unit,compose(state,step.base,model));
    }
    for (const [unit,state] of sampled) {
      this.states.set(unit,state);
      this.scene.apply(unit,state);
    }
  }

  finishGroup(effects) {
    const block = this.compile(effects);
    this.sample(block,block.duration,true,false);
    this.resetBlock(block);
  }

  resetBlock(block) {
    delete block.baseline;
    for (const step of block.steps) {
      delete step.base;
      delete step.committed;
      delete step.cuePlayed;
    }
  }

  clearClock() {
    cancelAnimationFrame(this.frame);
    this.frame = null;
  }

  stop() {
    this.clearClock();
    this.loop = null;
    this.repeats.clear();
    for (const {node,urls} of this.media.values()) {
      node.pause();
      for (const url of urls) URL.revokeObjectURL(url);
    }
    this.media.clear();
  }

  finishRunning() {
    if (!this.loop) return;
    this.clearClock();
    const {block} = this.loop;
    this.sample(block,Math.max(block.duration,performance.now()-this.loop.start),true,true,true);
    this.resetBlock(block);
    this.loop = null;
  }

  run(effects) {
    this.clearClock();
    const block = this.compile(effects);
    if (this.reduced || !block.duration) {
      this.sample(block,block.duration,true);
      this.resetBlock(block);
      if (this.repeats.size) this.frame = requestAnimationFrame(this.tick);
      return;
    }
    this.loop = {block,start:performance.now()};
    this.sample(block,0,false);
    this.frame = requestAnimationFrame(this.tick);
  }

  tick = (now) => {
    this.frame = null;
    for (const {step,start} of this.repeats.values()) {
      const model = step.sample.sample(now-start-step.start,step.base,false);
      this.states.set(step.unit,model);
      this.scene.apply(step.unit,model);
    }
    const loop = this.loop;
    if (!loop) {
      if (this.repeats.size) this.frame = requestAnimationFrame(this.tick);
      return;
    }
    const elapsed = Math.max(0,now-loop.start);
    const repeats = loop.block.steps.some((step) => step.sample.forever);
    this.sample(loop.block,elapsed,elapsed >= loop.block.duration && !repeats);
    if (elapsed >= loop.block.duration && !repeats) {
      this.resetBlock(loop.block);
      this.loop = null;
      if (this.repeats.size) this.frame = requestAnimationFrame(this.tick);
      return;
    }
    this.frame = requestAnimationFrame(this.tick);
  };

  visibility(hidden) {
    if (hidden) {
      this.clearClock();
      this.pausedAt = performance.now();
    } else if (this.pausedAt !== undefined) {
      const delay = performance.now()-this.pausedAt;
      if (this.loop) this.loop.start += delay;
      for (const repeat of this.repeats.values()) repeat.start += delay;
      this.pausedAt = undefined;
      if (this.loop || this.repeats.size) this.frame = requestAnimationFrame(this.tick);
    }
  }

  get hasMain() {
    return this.nextGroup < this.timeline.clicks.length;
  }

  forward(event) {
    const node = event?.target?.closest?.("[data-pl-target]");
    const target = Number(node?.getAttribute("data-pl-target"));
    const triggered = this.timeline.interactive.filter((group) => group.trigger === target);
    if (!triggered.length && this.artwork.media?.[target]?.tracks?.length) {
      this.mediaCommand(target,"media-play");
      return true;
    }
    if (!triggered.length && !this.hasMain) return false;
    this.finishRunning();
    if (!triggered.length) this.history.push(this.snapshot());
    for (const [unit,state] of this.states) {
      if (state.hideOnNext) {
        const hidden = {...state, hidden:true, hideOnNext:false};
        this.states.set(unit,hidden);
        this.scene.apply(unit,hidden);
      }
    }
    if (triggered.length) {
      const count = this.interactive.get(target) ?? 0;
      this.interactive.set(target,count+1);
      this.run(triggered[count % triggered.length].effects);
    } else {
      this.run(this.timeline.clicks[this.nextGroup++]);
    }
    return true;
  }

  backward() {
    if (!this.history.length) return false;
    this.clearClock();
    if (this.loop) this.resetBlock(this.loop.block);
    this.loop = null;
    this.repeats.clear();
    this.nextGroup -= 1;
    for (const {node} of this.media.values()) node.pause();
    this.restore(this.history.pop());
    return true;
  }

  transitionArtwork(mode) {
    return snapshotArtwork(this.root,this.artwork.morph ?? [],mode);
  }
}
