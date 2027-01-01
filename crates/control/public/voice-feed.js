// Plays what it is given as one piece, in the audio thread. Joining many short sounds leaves tiny clicks.
registerProcessor('voice-feed', class extends AudioWorkletProcessor {
  constructor() {
    super();
    this.parts = [];
    this.at = 0;
    this.port.onmessage = ({ data }) => {
      if (data === 'stop') { this.parts = []; this.at = 0; } else this.parts.push(data);
    };
  }
  process(inputs, [[out]]) {
    for (let i = 0; i < out.length && this.parts.length;) {
      const part = this.parts[0];
      // The mark after the last piece: everything before it has been played.
      if (part === 'end') { this.parts.shift(); this.port.postMessage('end'); continue; }
      const n = Math.min(out.length - i, part.length - this.at);
      out.set(part.subarray(this.at, this.at + n), i);
      i += n;
      this.at += n;
      if (this.at >= part.length) { this.parts.shift(); this.at = 0; }
    }
    return true;
  }
});
