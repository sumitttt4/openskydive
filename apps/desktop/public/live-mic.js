// AudioContext runs at 16 kHz. Transfer 20 ms at a time, without monitoring the mic.
class LiveMic extends AudioWorkletProcessor {
  constructor() {
    super()
    this.frame = new Float32Array(320)
    this.at = 0
  }
  process(inputs) {
    const mono = inputs[0]?.[0]
    if (mono) for (const sample of mono) {
      this.frame[this.at++] = sample
      if (this.at === this.frame.length) {
        this.port.postMessage({frame:this.frame, end:currentTime + mono.length/sampleRate}, [this.frame.buffer])
        this.frame = new Float32Array(320)
        this.at = 0
      }
    }
    return true
  }
}
registerProcessor("live-mic", LiveMic)
