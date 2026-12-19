let context: AudioContext | undefined

export function unlockSound() {
  try {
    context ??= new AudioContext()
    if (context.state === "suspended") {
      void context.resume().catch((e) => console.warn("Не удалось включить звук", e))
    }
  } catch (e) {
    console.warn("Звук недоступен", e)
  }
}

export function cue(event: "ready" | "go" | "finish" | "release") {
  if (context?.state !== "running") return
  const frequency = { ready: 440, go: 880, finish: 587, release: 1175 }[event]
  const duration = event === "go" ? 0.14 : 0.09
  const start = context.currentTime
  const tone = context.createOscillator()
  tone.frequency.value = frequency
  const envelope = context.createGain()
  envelope.gain.setValueAtTime(0, start)
  envelope.gain.linearRampToValueAtTime(0.1, start + 0.005)
  envelope.gain.linearRampToValueAtTime(0, start + duration)
  tone.connect(envelope).connect(context.destination)
  tone.start(start)
  tone.stop(start + duration)
}
