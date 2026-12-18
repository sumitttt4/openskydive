import {afterEach,expect,it,vi} from "vitest"
import {openMic} from "../microphone"

afterEach(()=>vi.unstubAllGlobals())
const headset={kind:"audioinput",deviceId:"usb",label:"Headset (EarPods) (0a12:431b)"}
function devices(){
  const stop=vi.fn()
  const getUserMedia=vi.fn().mockResolvedValue({getTracks:()=>[{stop}]})
  const enumerateDevices=vi.fn()
  vi.stubGlobal("navigator",{mediaDevices:{getUserMedia,enumerateDevices}})
  return {stop,getUserMedia,enumerateDevices}
}
it("requests the selected physical device after labels become visible and releases the probe",async()=>{
  const {stop,getUserMedia,enumerateDevices}=devices()
  enumerateDevices.mockResolvedValueOnce([]).mockResolvedValueOnce([headset,{...headset,deviceId:"default"}])
  await openMic("Headset (EarPods)",()=>false)
  expect(stop).toHaveBeenCalledOnce()
  expect(getUserMedia).toHaveBeenLastCalledWith({audio:expect.objectContaining({deviceId:{exact:"usb"}})})
})
it("never substitutes another microphone for two identically named inputs",async()=>{
  const {getUserMedia,enumerateDevices}=devices()
  enumerateDevices.mockResolvedValue([headset,{...headset,deviceId:"usb2"}])
  await expect(openMic("Headset (EarPods)",()=>false)).rejects.toThrow("ambiguous")
  expect(getUserMedia).not.toHaveBeenCalled()
})
it("does not reopen the mic after cancellation while waiting for permission",async()=>{
  const {stop,getUserMedia,enumerateDevices}=devices()
  enumerateDevices.mockResolvedValueOnce([]).mockResolvedValueOnce([headset])
  await expect(openMic("Headset (EarPods)",()=>getUserMedia.mock.calls.length>0)).rejects.toThrow("Stopped")
  expect(stop).toHaveBeenCalledOnce()
  expect(getUserMedia).toHaveBeenCalledOnce()
})
it("reports permission denial without retrying",async()=>{
  const {getUserMedia}=devices()
  getUserMedia.mockRejectedValue(new DOMException("Blocked","NotAllowedError"))
  await expect(openMic("default",()=>false)).rejects.toMatchObject({name:"NotAllowedError"})
  expect(getUserMedia).toHaveBeenCalledOnce()
})
