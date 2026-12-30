// Alert sounds, made here instead of shipped as files.
export const sounds = ['none', 'chime', 'pop', 'arcade'];
let audio;

export function play(name, volume = 40) {
  if (name === 'none' || !sounds.includes(name) || !volume) return;
  audio ||= new AudioContext();
  audio.resume?.();
  const out = audio.createGain(), start = audio.currentTime + .03;
  out.gain.value = (volume / 100) ** 1.6 * .5;
  out.connect(audio.destination);
  // One note: when it starts, how long it rings, its pitch, where the pitch ends.
  const note = (at, length, from, to, type, level = 1) => {
    const o = audio.createOscillator(), g = audio.createGain();
    o.type = type;
    o.frequency.setValueAtTime(from, start + at);
    if (to !== from) o.frequency.exponentialRampToValueAtTime(to, start + at + length * .6);
    g.gain.setValueAtTime(0, start + at);
    g.gain.linearRampToValueAtTime(level, start + at + .008);
    g.gain.exponentialRampToValueAtTime(.001, start + at + length);
    o.connect(g).connect(out);
    o.start(start + at);
    o.stop(start + at + length + .05);
  };
  if (name === 'chime') for (const [at, pitch] of [[0, 659.25], [.13, 987.77]]) { note(at, 1.1, pitch, pitch, 'sine'); note(at, .5, pitch * 2, pitch * 2, 'sine', .22); }
  if (name === 'pop') { note(0, .16, 320, 760, 'sine'); note(.1, .2, 480, 1080, 'sine', .8); }
  if (name === 'arcade') [523.25, 659.25, 783.99, 1046.5].forEach((p, i) => note(i * .075, i === 3 ? .35 : .09, p, p, 'square', .32));
}
