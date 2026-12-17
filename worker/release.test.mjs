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

test("only the reviewed public beta appears and stable downloads remain separate",async t=>{
  const tag="test-0.3.0-50043872903";
  const prefix="https://github.com/sumitttt4/openskydive/releases/download/"+tag+"/";
  const assets=[
    ["OpenSkydive_0.3.0_x64-setup.exe","0c521fb810788dd9472ed9b1b921e1ce7499a6286daba27cf196246ab74594a9"],
    ["OpenSkydive_0.3.0_x64_en-US.msi","ed6336bd60c064051464c51f30e421d444fcf917be0179545c3c693df9745d18"],
    ["SHA256SUMS.txt","6c0328b869309a041d58b29f113526275a6f3451b9d28305ee16509aa6b08b2e"]
  ].map(([name,digest])=>({name,digest:"sha256:"+digest,state:"uploaded",size:42,browser_download_url:prefix+name}));
  const beta={tag_name:tag,prerelease:true,draft:false,assets};
  let response=beta;
  t.mock.method(globalThis,"fetch",async url=>url.endsWith("/tags/"+tag)?Response.json(response):new Response("",{status:404}));
  const request=path=>worker.fetch(new Request("https://openskydive.live"+path),{});
  const read=async()=> (await request("/api/release")).json();
  const result=await read();
  assert.equal(result.available,false);
  assert.equal(result.beta.exe.url,assets[0].browser_download_url);
  assert.equal(result.beta.msi.url,assets[1].browser_download_url);
  assert.equal((await request("/download/windows")).headers.get("location"),"/download");
  for(const change of [{draft:true},{prerelease:false},{tag_name:"other"},{assets:assets.slice(1)},
    {assets:[{...assets[0],digest:"sha256:"+hash},...assets.slice(1)]},
    {assets:[{...assets[0],browser_download_url:"https://example.org"},...assets.slice(1)]}]){
    response={...beta,...change};
    assert.equal((await read()).beta,null);
  }
});
