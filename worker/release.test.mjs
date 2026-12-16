import test from "node:test";
import assert from "node:assert/strict";
import worker from "./index.ts";
const files=["app-x64-setup.exe","app-x64.msi","SHA256SUMS.txt","WINDOWS-SIGNED.txt"];
test("only the latest complete, marked release can be downloaded",async t=>{
  let release;
  t.mock.method(globalThis,"fetch",async()=>Response.json(release));
  for(const [names,props,ready] of [
    [files,{},true],[files.slice(0,3),{},false],[files.slice(1),{},false],
    [files,{prerelease:true},false],[files,{draft:true},false],
    [["other.exe",...files.slice(1)],{},false],[files.filter(n=>!n.startsWith("SHA")),{},false]
  ]){
    release={tag_name:"v1",...props,assets:names.map(name=>({name,state:"uploaded",size:42,
      browser_download_url:"https://github.com/sumitttt4/openskydive/releases/download/v1/"+name}))};
    const request=path=>worker.fetch(new Request("https://openskydive.live"+path),{});
    assert.equal((await (await request("/api/release")).json()).available,ready);
    assert.equal((await request("/download/windows")).headers.get("location"),ready?"/releases/v1/app-x64-setup.exe":"/download");
  }
});
