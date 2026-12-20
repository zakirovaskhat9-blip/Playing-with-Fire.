const api=globalThis.browser||chrome;
api.runtime.onMessage.addListener((m,s,reply)=>{
 if(!s.tab||!/^https:\/\/(gemini\.google\.com|chatgpt\.com|chat\.deepseek\.com)\//.test(s.url)||!['pair','poll','reply','stop'].includes(m.op))return false;
 fetch('http://127.0.0.1:18765/'+m.op,{method:'POST',headers:{'X-Orbit':'1'},body:m.data,credentials:'omit',redirect:'error',signal:AbortSignal.timeout(4500)})
 .then(r=>r.text()).then(reply).catch(()=>reply('OFFLINE'));return true;
});
