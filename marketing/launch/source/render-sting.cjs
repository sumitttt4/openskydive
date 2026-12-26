// Exports sting.html to video. Usage: node render-sting.cjs <audio file> <out.mp4> [--still t1,t2,... out-folder]
const {chromium}=require("playwright"),fs=require("fs"),path=require("path"),os=require("os"),{execFileSync}=require("child_process")
const [audio,out,flag,times,folder]=process.argv.slice(2),FPS=60
;(async()=>{
  const list=flag==="--still"?times.split(",").map(Number):null
  const dir=list?folder:fs.mkdtempSync(path.join(os.tmpdir(),"sting-"));fs.mkdirSync(dir,{recursive:true})
  const browser=await chromium.launch(),jobs=Math.min(4,os.cpus().length),url="file://"+path.join(__dirname,"sting.html")+"#export"
  const total=list?list.length:Math.round(5.2667*FPS)
  await Promise.all(Array.from({length:jobs},async(_,j)=>{
    const page=await browser.newPage();page.on("pageerror",e=>{console.error(e);process.exitCode=1})
    await page.goto(url);await page.evaluate(()=>ready)
    for(let i=j;i<total;i+=jobs){
      const data=await page.evaluate(t=>{draw(t);return document.getElementById("c").toDataURL("image/png")},list?list[i]:i/FPS)
      fs.writeFileSync(path.join(dir,String(i).padStart(4,"0")+".png"),Buffer.from(data.split(",")[1],"base64"))
    }
  }))
  await browser.close()
  if(list)return
  execFileSync("ffmpeg",["-v","error","-y","-framerate",FPS,"-i",path.join(dir,"%04d.png"),"-i",audio,"-map","0:v","-map","1:a","-c:v","libx264","-preset","medium","-crf","17",
    "-vf","scale=out_color_matrix=bt709:out_range=tv:flags=lanczos+accurate_rnd+full_chroma_int+full_chroma_inp,format=yuv420p","-colorspace","bt709","-color_primaries","bt709","-color_trc","bt709","-c:a","copy","-movflags","+faststart",out])
  fs.rmSync(dir,{recursive:true})
})()
