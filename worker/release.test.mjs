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
  const tag="test-0.4.0-50593159353";
  const prefix="https://github.com/sumitttt4/openskydive/releases/download/"+tag+"/";
  const assets=[
    ["OpenSkydive_0.4.0_x64-setup.exe","22a018e27acd29569c0daf22742d2bf688730cdb1fe08ecb6ddb4518e8218c9b"],
    ["OpenSkydive_0.4.0_x64_en-US.msi","23c2f83fb435172afc0e38f2b07c745dee5e5da9cf1483ff5f7fd334fa9ef749"],
    ["SHA256SUMS.txt","d9f6dae1e234e4fb0f95f00377f893f4081e92a806c553597ea5d6d8d8684a88"]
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

test("Android download needs a published release whose checksum matches",async t=>{
  const make=(version,change={})=>{
    const name="OpenSkydive-"+version+".apk",tag="android-v"+version;
    const url=n=>"https://github.com/sumitttt4/openskydive/releases/download/"+tag+"/"+n;
    return {tag_name:tag,prerelease:true,draft:false,assets:[name,"SHA256SUMS.txt"].map(n=>(
      {name:n,state:"uploaded",size:42,digest:"sha256:"+hash,browser_download_url:url(n)})),...change};
  };
  let list,sum=hash+"  OpenSkydive-0.10.0.apk\n";
  t.mock.method(globalThis,"fetch",async url=>{
    if(url.includes("/releases?"))return Response.json(list);
    if(url.endsWith("SHA256SUMS.txt"))return new Response(sum);
    if(url.endsWith("OpenSkydive-0.10.0.apk"))return new Response("apk");
    return new Response("",{status:404});
  });
  const request=path=>worker.fetch(new Request("https://openskydive.live"+path),{});
  const read=async()=>(await (await request("/api/release")).json()).android;
  list=[make("0.9.0"),make("0.10.0"),{tag_name:"v9.0.0",draft:false}];
  assert.deepEqual(await read(),{version:"0.10.0",name:"OpenSkydive-0.10.0.apk",size:42,sha256:hash,url:"/download/android"});
  const file=await request("/download/android");
  assert.equal(file.headers.get("content-type"),"application/vnd.android.package-archive");
  assert.match(file.headers.get("content-disposition"),/OpenSkydive-0\.10\.0\.apk/);
  assert.equal(await file.text(),"apk");
  for(const bad of [[],[make("0.10.0",{draft:true})],[make("0.10.0",{assets:[]})]]){
    list=bad;
    assert.equal(await read(),null);
    assert.equal((await request("/download/android")).headers.get("location"),"/download");
  }
  list=[make("0.10.0")];sum="b".repeat(64)+"  OpenSkydive-0.10.0.apk";
  assert.equal(await read(),null);
});

test("a refused GitHub lookup keeps the last good answer, a removed release does not",async t=>{
  const tag="test-0.4.0-50593159353",saved=new Map();
  globalThis.caches={default:{
    put:async(k,r)=>void saved.set(k,await r.text()),
    match:async k=>saved.has(k)?new Response(saved.get(k)):undefined,
    delete:async k=>saved.delete(k)
  }};
  t.after(()=>{delete globalThis.caches});
  const prefix="https://github.com/sumitttt4/openskydive/releases/download/"+tag+"/";
  const assets=[
    ["OpenSkydive_0.4.0_x64-setup.exe","22a018e27acd29569c0daf22742d2bf688730cdb1fe08ecb6ddb4518e8218c9b"],
    ["OpenSkydive_0.4.0_x64_en-US.msi","23c2f83fb435172afc0e38f2b07c745dee5e5da9cf1483ff5f7fd334fa9ef749"],
    ["SHA256SUMS.txt","d9f6dae1e234e4fb0f95f00377f893f4081e92a806c553597ea5d6d8d8684a88"]
  ].map(([name,digest])=>({name,digest:"sha256:"+digest,state:"uploaded",size:42,browser_download_url:prefix+name}));
  let status=200;
  t.mock.method(console,"error",()=>{});
  t.mock.method(globalThis,"fetch",async url=>{
    if(!url.endsWith("/tags/"+tag))return new Response("",{status:404});
    if(status===0)throw Error("offline");
    return status===200?Response.json({tag_name:tag,prerelease:true,draft:false,assets}):new Response("{}",{status});
  });
  const beta=async()=>(await (await worker.fetch(new Request("https://openskydive.live/api/release"),{})).json()).beta;
  status=403;assert.equal(await beta(),null);
  status=200;assert.equal((await beta()).exe.name,assets[0].name);
  for(status of [403,429,500,0])assert.equal((await beta())?.exe.name,assets[0].name);
  status=404;assert.equal(await beta(),null);
  status=403;assert.equal(await beta(),null);
});

test("only the newest published and verified Windows preview is offered",async t=>{
  const make=(version,run,exe,msi,sums,change={})=>{
    const tag="test-"+version+"-"+run;
    return {tag_name:tag,prerelease:true,draft:false,assets:[["OpenSkydive_"+version+"_x64-setup.exe",exe],["OpenSkydive_"+version+"_x64_en-US.msi",msi],["SHA256SUMS.txt",sums]]
      .map(([name,digest])=>({name,digest:"sha256:"+digest,state:"uploaded",size:42,browser_download_url:"https://github.com/sumitttt4/openskydive/releases/download/"+tag+"/"+name})),...change};
  };
  const old=make("0.4.0","50593159353","22a018e27acd29569c0daf22742d2bf688730cdb1fe08ecb6ddb4518e8218c9b","23c2f83fb435172afc0e38f2b07c745dee5e5da9cf1483ff5f7fd334fa9ef749","d9f6dae1e234e4fb0f95f00377f893f4081e92a806c553597ea5d6d8d8684a88");
  const current=make("0.6.0","52101739927",
    "398df8250f129730954d597e59fe8821db8dcc5e34e212be27a67dd6e55f58e3",
    "d1318b90fde7382bf2ebdce8385841aa89d8a6aa3250552f2aecf8502171f3a5",
    "dbd98f0404a979ce25087666ec0f7905684d150a14296a633ee6d4a7e1330645");
  const next=change=>make("0.6.1","52111634276","73a9292981be69c25ecf0b55830444ae430730bc46508ad41f8d700afb20a1e4","dbf4b8725ea4b663fbdc8a6b5e88aad78dbbbf744e0df68666d3f18c64445032","3021afaa485126e4be6f4aab481ff3310f16a70f13a3a2e703bf2e4c859f5da8",change);
  let releases;
  t.mock.method(globalThis,"fetch",async url=>{
    const found=releases.find(r=>url.endsWith("/tags/"+r.tag_name));
    return found?Response.json(found):new Response("",{status:404});
  });
  const beta=async()=>(await (await worker.fetch(new Request("https://openskydive.live/api/release"),{})).json()).beta;
  releases=[old];assert.equal((await beta()).version,"0.4.0 Preview");
  releases=[old,current,next({draft:true})];
  const live=await beta();
  assert.equal(live.version,"0.6.0 Preview");
  assert.deepEqual([live.exe.url,live.msi.url,live.checksumsUrl],current.assets.map(a=>a.browser_download_url));
  const latest=make("0.6.2","52122164073",
    "11056e66618e8c76a2ec242a99851a62ed3700047885a593f4868b72ad50279a",
    "ef537327fc13916f66ac386cf9c24f0d8e80ab7ebabc5567a255ec45807ec1f6",
    "2b8c24725fe851f9b43ac5e223cf02ff1f35e69b49cedc64a2c5874237a76b27");
  releases=[old,current,next({draft:true}),latest];
  const preview=await beta();
  assert.equal(preview.version,"0.6.2 Preview");
  assert.deepEqual([preview.exe.url,preview.msi.url,preview.checksumsUrl],latest.assets.map(a=>a.browser_download_url));
  for(const change of [{draft:true},{prerelease:false},{assets:latest.assets.slice(0,2)},
    ...latest.assets.map(file=>({assets:latest.assets.map(a=>a===file?{...a,digest:"sha256:"+hash}:a)}))]){
    releases=[old,current,next({draft:true}),{...latest,...change}];
    assert.equal((await beta()).version,"0.6.0 Preview");
  }
  releases=[old,current,next()];
  const shown=await beta();
  assert.equal(shown.version,"0.6.1 Preview");
  assert.equal(shown.exe.url,next().assets[0].browser_download_url);
  for(const bad of [{draft:true},{prerelease:false},{assets:next().assets.map(a=>({...a,digest:"sha256:"+hash}))}]){
    releases=[old,next(bad)];assert.equal((await beta()).version,"0.4.0 Preview");
  }
});
