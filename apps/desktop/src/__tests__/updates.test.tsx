import {it,expect,vi,afterEach} from "vitest"
import {cleanup,fireEvent,screen,render} from "@testing-library/react"
import {invoke} from "@tauri-apps/api/core"
import * as runtime from "../tauriApi"
import {UpdateNotice} from "../components/UpdateNotice"

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}))
afterEach(()=>{cleanup();vi.restoreAllMocks();vi.clearAllMocks()})
function setup(installable:boolean){
  vi.spyOn(runtime,"isTauriRuntime").mockReturnValue(true)
  vi.spyOn(runtime.api,"checkForUpdate").mockResolvedValue({installable,current:"0.1.0",latest:"0.2.0",url:"https://github.com/sumitttt4/openskydive/releases/tag/v0.2.0",notes:""})
  render(<UpdateNotice enabled/>)
}
it("does not auto-install a detected release",async()=>{
  setup(true)
  vi.spyOn(window,"confirm").mockReturnValue(false)
  const button=await screen.findByText("Install 0.2.0")
  expect(invoke).not.toHaveBeenCalled()
  fireEvent.click(button)
  expect(invoke).not.toHaveBeenCalled()
})
it("surfaces a rejected update without retrying or opening a fallback URL",async()=>{
  setup(true)
  vi.spyOn(window,"confirm").mockReturnValue(true)
  vi.mocked(invoke).mockRejectedValueOnce("Signature failed")
  fireEvent.click(await screen.findByText("Install 0.2.0"))
  await screen.findByText("Signature failed")
  expect(invoke).toHaveBeenCalledExactlyOnceWith("install_update",{version:"0.2.0"})
})
it("does not offer in-app install without signing configuration",async()=>{
  setup(false)
  await screen.findByText("Update to 0.2.0")
  expect(screen.queryByText("Install 0.2.0")).toBeNull()
  expect(invoke).not.toHaveBeenCalled()
})
