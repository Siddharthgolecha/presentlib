// Presentation audio lives outside the slide artwork so a track can span slides.
const MAX_ACTIVE_CLIPS = 32;
const MAX_ACTIVE_BYTES = 32 * 1024 * 1024;
export class PresentationAudio {
  constructor(stage, onError) {
    this.stage = stage;
    this.onError = onError;
    this.music = new Map();
    this.cues = new Set();
    this.assets = new Map();
    this.cueBlocked = false;
    this.activeBytes = 0;
    this.limitReported = false;
    this.control = document.createElement("button");
    this.control.type = "button";
    this.control.className = "pl-enable-audio";
    this.control.textContent = "Enable audio";
    this.control.addEventListener("click", () => {
      this.cueBlocked = false;
      for (const track of this.music.values()) {
        if (track.blocked) this.play(track);
      }
      this.updateControl();
    });
  }

  move(index) {
    this.stopCues();
    this.assets.clear();
    this.limitReported = false;
    for (const [start, track] of this.music) {
      if (index < start || index >= track.end) this.release(track);
    }
    this.updateControl();
  }

  prepare(artwork) {
    for (const [key, {mime, data}] of Object.entries(artwork?.assets ?? {})) {
      if (!["audio/wav", "audio/mpeg", "audio/mp4"].includes(mime)) continue;
      const bytes = Uint8Array.from(atob(data), byte => byte.charCodeAt(0));
      this.assets.set(key, new Blob([bytes], {type:mime}));
    }
  }

  startMusic(index, settings) {
    if (!settings || this.music.has(index)) return;
    const clip = this.clip(settings.source);
    if (!clip) return;
    clip.start = index;
    clip.end = index + settings.slides;
    clip.node.loop = settings.loopPlayback;
    clip.node.volume = 0.8;
    this.music.set(index, clip);
    if (!document.hidden) this.play(clip);
  }

  playCue(source) {
    if (!source || document.hidden) return;
    const clip = this.clip(source);
    if (!clip) return;
    this.cues.add(clip);
    this.play(clip);
  }

  clip(source) {
    const blob = this.assets.get(source);
    if (!blob) return null;
    if (this.music.size + this.cues.size >= MAX_ACTIVE_CLIPS || this.activeBytes + blob.size > MAX_ACTIVE_BYTES) {
      if (!this.limitReported) {
        this.onError?.(new Error("Presentation audio exceeds the active playback limit"));
        this.limitReported = true;
      }
      return null;
    }
    this.activeBytes += blob.size;
    const url = URL.createObjectURL(blob);
    const node = new Audio(url);
    node.preload = "auto";
    const clip = {node, url, bytes:blob.size, blocked:false, released:false};
    node.addEventListener("ended", () => this.release(clip), {once:true});
    node.addEventListener("error", () => {
      if (clip.released) return;
      this.release(clip);
      this.onError?.(new DOMException("Presentation audio could not be decoded", "NotSupportedError"));
    }, {once:true});
    return clip;
  }

  play(clip) {
    clip.blocked = false;
    clip.node.play().catch(error => {
      if (clip.released || error.name === "AbortError") return;
      if (error.name === "NotAllowedError") {
        if (clip.start !== undefined) clip.blocked = true;
        else {
          this.release(clip);
          this.cueBlocked = true;
        }
        this.updateControl();
      } else {
        this.release(clip);
        this.onError?.(error);
      }
    });
  }

  release(clip) {
    if (clip.released) return;
    clip.released = true;
    this.activeBytes -= clip.bytes;
    clip.node.pause();
    clip.node.removeAttribute("src");
    clip.node.load();
    URL.revokeObjectURL(clip.url);
    if (clip.start === undefined) this.cues.delete(clip);
    else this.music.delete(clip.start);
    this.updateControl();
  }

  updateControl() {
    if (this.cueBlocked || [...this.music.values()].some(track => track.blocked)) {
      if (this.control.parentNode !== this.stage) this.stage.append(this.control);
    } else {
      this.control.remove();
    }
  }

  stopCues() {
    this.cueBlocked = false;
    for (const cue of this.cues) this.release(cue);
  }

  visibility(hidden) {
    if (hidden) {
      this.stopCues();
      for (const track of this.music.values()) track.node.pause();
    } else {
      for (const track of this.music.values()) {
        if (!track.blocked) this.play(track);
      }
    }
  }

  stop() {
    this.move(-1);
    this.control.remove();
  }
}
