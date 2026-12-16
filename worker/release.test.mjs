import test from "node:test";
import assert from "node:assert/strict";
import worker from "./index.ts";
const files=["app-x64-setup.exe","app-x64.msi","SHA256SUMS.txt","WINDOWS-SIGNED.txt"];
const hash="a".repeat(64);
const base="https://github.com/sumitttt4/openskydive/releases/download/v1/";
const sums=files.slice(0,2).map(n=>hash+"  "+n).join("\r\n");
const stamp="Windows Authenticode signatures validated for 1";
for(const [label,options] of Object.entries({
  valid:{ready:true},draft:{draft:true},preview:{prerelease:true},
  missingExe:{names:files.slice(1)},missingMsi:{names:files.filter(n=>!n.endsWith("msi"))},
  noMarker:{names:files.slice(0,3)},noChecksum:{names:files.filter(n=>!n.startsWith("SHA"))},
  wrongVersion:{stamp:stamp+"0"},wrongHash:{sums:sums.replace("a","b")},
  missingDigest:{digest:null},duplicate:{names:[...files,files[0]]},
  oldAsset:{base:base.replace("v1","v0")},unavailable:{status:503},
  wrongFile:{sums:sums.replace("app-x64.msi","other.msi")}
})){
  test("Windows release gate / "+label,async t=>{
    const release={tag_name:"v1",draft:options.draft,prerelease:options.prerelease,
      assets:(options.names??files).map(name=>({name,state:"uploaded",size:42,
        digest:options.digest===null?null:"sha256:"+hash,browser_download_url:(options.base??base)+name}))};
    t.mock.method(globalThis,"fetch",async url=>{
      if(url.endsWith("/latest"))return Response.json(release);
      if(url.endsWith("SHA256SUMS.txt"))return new Response(options.sums??sums,{status:options.status??200});
      if(url.endsWith("WINDOWS-SIGNED.txt"))return new Response(options.stamp??stamp);
      throw Error("Unexpected request");
    });
    const request=path=>worker.fetch(new Request("https://openskydive.live"+path),{});
    assert.equal((await (await request("/api/release")).json()).available,!!options.ready);
    assert.equal((await request("/download/windows")).headers.get("location"),options.ready?"/releases/v1/app-x64-setup.exe":"/download");
    if(!options.ready)assert.equal((await request("/releases/v1/app-x64-setup.exe")).status,404);
  })
}
