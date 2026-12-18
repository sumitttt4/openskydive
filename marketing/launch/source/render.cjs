const {chromium}=require('playwright');const path=require('path');
(async()=>{const b=await chromium.launch({args:['--use-gl=swiftshader','--enable-unsafe-swiftshader','--allow-file-access-from-files']});
const D=__dirname;const only=process.argv[2];
for(const [s,w,h] of [['poster',1080,1350],['runs',2000,1125],['approve',2000,1125],['voices',2000,1125]]){
  if(only&&only!==s)continue;
  const p=await b.newPage({viewport:{width:w,height:h},deviceScaleFactor:1});
  p.on('pageerror',e=>console.log(s,'ERR',e.message));
  await p.goto('file://'+path.join(D,'launch.html')+'?s='+s);await p.waitForSelector('body[data-ready]');await p.waitForTimeout(600);
  await p.screenshot({path:path.join(D,'..','out-'+s+'.png')});await p.close();}
await b.close();})();
