const fs=require("fs"),assert=require("node:assert/strict"),vm=require("node:vm");
(async()=>{
for(const source of ['Gemini','ChatGPT','DeepSeek']){
let handler,replied,clicked=false,written='',count=0;
const id='1234567890abcdef',key='a'.repeat(32);
const ctx={setTimeout:cb=>setImmediate(cb),document:{
querySelectorAll:s=>s.startsWith('model')?[{innerText:'ORB'+id+' 0000010010010000000000010010110000000001 END'+id}]:s.startsWith('button')?[{getClientRects:()=>[1],click:()=>clicked=true}]:[{getClientRects:()=>[1],focus(){},tagName:'DIV'}],
execCommand:(x,y,z)=>{written=z;return true}
},browser:{runtime:{onMessage:{addListener:fn=>handler=fn},sendMessage:async({op,data})=>{
if(op==='pair')return key;
if(op==='poll')return count++===0?id+'\ntest':'DENIED';
if(op==='reply')replied=data;
}}}};
vm.runInNewContext(fs.readFileSync('Firefox/client.js','utf8'),ctx);
await new Promise(r=>handler({source,code:'abc'},null,r));
await new Promise(r=>setTimeout(r,40));
assert(clicked);assert.equal(written,'test');assert.equal(replied,key+'\n'+source+'\n'+id+'\n0000010010010000000000010010110000000001');console.log(source,'mock OK');
}
})();


;(async()=>{
 for(const dir of ['Firefox','Chromium']){
  for(const manual of [true,false]){
   let sent;
   let elements={'#pair':{},'#stop':{},'#state':{},details:{open:manual},input:{value:manual?'0123456789abcdef':'Playing with Fire'}};
   const browser={tabs:{query:async()=>[{id:3,url:'https://chatgpt.com/'}],sendMessage:async(id,data)=>{sent=data;return 'OK'}},scripting:{executeScript:async()=>{}}};
   vm.runInNewContext(fs.readFileSync(dir+'/popup.js','utf8'),{browser,URL,document:{querySelector:s=>elements[s]}});
   await elements['#pair'].onclick();
   assert.equal(sent.code,manual?'0123456789abcdef':'@auto');
   assert.equal(sent.source,'ChatGPT');
   assert.equal(elements['#state'].textContent,'OK');
  }
  console.log(dir+' pairing modes OK');
 }
})()
