#!/usr/bin/env node
/** 在 WebView2 页面里执行一段 JS：node scripts/dev/eval.mjs <port> "<expr>" */
import CDP from "chrome-remote-interface";

const port = Number(process.argv[2] || 9222);
const actions = {
  minimize: 'document.querySelector(".win-controls button").click()',
  maximize: 'document.querySelectorAll(".win-controls button")[1].click()',
  close: 'document.querySelector(".win-controls .close").click()',
  "open-first": 'document.querySelectorAll(".sh-row")[0]?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))',
  "open-second": 'document.querySelectorAll(".sh-row")[1]?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))',
  "open-button": '[...document.querySelectorAll("button")].find((b) => b.textContent.includes("打开这本书"))?.click()',
  "agent-deny": '(async()=>await window.__novalAgentTool("finalize"))()',
  "stream-probe": '(async()=>{const {Channel}=await import("http://localhost:1420/node_modules/.vite/deps/@tauri-apps_api_core.js").catch(()=>({}));return "skip";})()',
  "open-agent": '(async()=>{const b=[...document.querySelectorAll(".rail-item")].find(x=>x.getAttribute("aria-label")==="Agent");if(!b)return "NO_BUTTON";b.click();await new Promise(r=>setTimeout(r,400));return document.querySelector(".agent")?"PANEL_OPEN":"NO_PANEL";})()',
  "agent-panel-state": '(async()=>{const p=document.querySelector(".agent");if(!p)return "NO_PANEL";return JSON.stringify({state:p.querySelector(".agent-state").textContent,hint:p.querySelector(".agent-key-hint").textContent,sendDisabled:p.querySelector(".agent-actions .btn").disabled,output:p.querySelector(".agent-output").textContent.slice(0,40)});})()',
  "loop-success": '(async()=>{const a=await window.__TAURI_INTERNALS__.invoke("book_active");const script=[{text:"",calls:[{id:"c1",name:"write_prose",arguments:{rel:"章节/正文/第010章.md",content:"循环写出的第十章。"}}],finished:true},{text:"完成",calls:[],finished:true}];const r=await window.__TAURI_INTERNALS__.invoke("agent_run",{bookId:a.id,script});const back=await window.__TAURI_INTERNALS__.invoke("read_managed",{bookId:a.id,rel:"章节/正文/第010章.md"});return JSON.stringify({stop:r.stop,rounds:r.rounds,content:back.content,rev:back.revision.slice(0,8)});})()',
  "agent-send-fail": '(async()=>{const p=document.querySelector(".agent");if(!p)return "NO_PANEL";const base=p.querySelector("#agent-base");const key=p.querySelector("#agent-key");const ta=p.querySelector(".agent-input");const set=(el,v)=>{const d=Object.getOwnPropertyDescriptor(el.constructor.prototype,"value");d.set.call(el,v);el.dispatchEvent(new Event("input",{bubbles:true}));};set(base,"http://127.0.0.1:1/v1");set(key,"sk-test");set(ta,"写一章正文");await new Promise(r=>setTimeout(r,200));const btn=p.querySelector(".agent-actions .btn");if(btn.disabled)return "SEND_DISABLED";btn.click();await new Promise(r=>setTimeout(r,4000));return JSON.stringify({state:p.querySelector(".agent-state").textContent,err:p.querySelector(".agent-error")?p.querySelector(".agent-error").textContent.slice(0,60):null});})()',
  "validators-demo": '(async()=>{const r=await window.__TAURI_INTERNALS__.invoke("validators_run",{input:{chapter:2,prose:"众所周知，我立刻走了。",outline:{beats:["他收摊"],wordTarget:{min:100,max:2000}},banned:{banned:["众所周知"],fatigue:["立刻"],aiTone:[]},world:{},style:{pov:"third"},cognitionConfirmed:false,hasPrevious:true,links:[]}});return JSON.stringify({bannedBlocking:r.banned.blocking.length,density:r.banned.data.fatigue.density,worldError:r.worldCheck.error,continuity:r.continuity.data.linked,cognition:r.cognition.data.confirmed,styleViolations:r.style.data.violations.length,citations:r.citation});})()',
  "orchestration-demo": '(async()=>{let s={rejections:0,escalated:false,bookEpoch:1,cancelled:false};for(let i=0;i<3;i++){s=await window.__TAURI_INTERNALS__.invoke("orchestration_step",{state:s,ok:false,currentEpoch:1});}const esc=s.escalated;const reset=await window.__TAURI_INTERNALS__.invoke("orchestration_step",{state:s,ok:true,currentEpoch:1});const cancel=await window.__TAURI_INTERNALS__.invoke("orchestration_step",{state:s,ok:true,currentEpoch:9});return JSON.stringify({escalated:esc,afterSuccess:reset.rejections,cancelled:cancel.cancelled});})()',
  "review-parse-demo": '(async()=>{const ok=await window.__TAURI_INTERNALS__.invoke("review_parse",{text:JSON.stringify({conclusion:"pass",scope:{from:1,to:3},revisions:["rev1"]}),currentRevision:"rev2"});let bad;try{await window.__TAURI_INTERNALS__.invoke("review_parse",{text:"{oops",currentRevision:null});bad="NO_ERROR";}catch(e){bad=(e&&e.message)||"err";}return JSON.stringify({current:ok.current,warning:!!ok.warning,bad:bad.slice(0,30)});})()',
  "mock-agent-run": '(async()=>{const a=await window.__TAURI_INTERNALS__.invoke("book_active");const chat={provider:"openai",baseUrl:"http://127.0.0.1:18080/v1",apiKey:"mock-key",model:"mock-model",messages:[{role:"user",content:"写第011章"}],maxTokens:128,allowInsecure:true};const r=await window.__TAURI_INTERNALS__.invoke("agent_run_chat",{bookId:a.id,chat,maxRounds:4});let back=null;try{const f=await window.__TAURI_INTERNALS__.invoke("read_managed",{bookId:a.id,rel:"章节/正文/第011章.md"});back={content:f.content,rev:f.revision.slice(0,8)};}catch(e){back="ERR:"+(e&&e.code);}return JSON.stringify({stop:r.stop,rounds:r.rounds,calls:r.toolCalls,finalText:r.finalText,steps:r.steps.map(s=>s.tool+":"+(s.allowed?"放":"拒")),file:back});})()',
  "mock-stream": '(async()=>{const chunks=[];const res=await window.__TAURI_INTERNALS__.invoke("llm_stream",{args:{provider:"openai",baseUrl:"http://127.0.0.1:18080/v1",apiKey:"mock-key",model:"mock-model",messages:[{role:"user",content:"hi"}],maxTokens:64,allowInsecure:true},onEvent:{onmessage:(e)=>chunks.push(e)}});return JSON.stringify({text:(res.text||"").slice(0,40),chunks:chunks.length,lines:res.lines});})()',
  "mock-stream2": '(async()=>{const r=await window.__novalStream({provider:"openai",baseUrl:"http://127.0.0.1:18080/v1",apiKey:"mock-key",model:"mock-model",messages:[{role:"user",content:"hi"}],maxTokens:64,allowInsecure:true});return JSON.stringify({text:(r.summary.text||"").slice(0,30),chunks:r.chunks.length,lines:r.summary.lines});})()',
  "agent-send-mock": '(async()=>{const p=document.querySelector(".agent");if(!p)return "NO_PANEL";const set=(el,v)=>{const d=Object.getOwnPropertyDescriptor(el.constructor.prototype,"value");d.set.call(el,v);el.dispatchEvent(new Event("input",{bubbles:true}));};const base=p.querySelector("#agent-base");const key=p.querySelector("#agent-key");const ta=p.querySelector(".agent-input");set(base,"http://127.0.0.1:18080/v1");set(key,"mock-key");set(ta,"写第 11 章，接着上一章的钟声。");await new Promise(r=>setTimeout(r,200));const btn=p.querySelector(".agent-actions .btn");if(btn.disabled)return "SEND_DISABLED";btn.click();await new Promise(r=>setTimeout(r,6000));const ctx=[...p.querySelectorAll(".agent-context li")].map(li=>li.textContent.replace(/\s+/g," ").trim());return JSON.stringify({state:p.querySelector(".agent-state").textContent,err:p.querySelector(".agent-error")?p.querySelector(".agent-error").textContent.slice(0,60):null,ctx,steps:[...p.querySelectorAll(".agent-steps li")].map(li=>li.textContent.replace(/\s+/g," ").trim()),out:p.querySelector(".agent-output").textContent.slice(0,40)});})()',
  "agent-run-ok": '(async()=>{const a=await window.__TAURI_INTERNALS__.invoke("book_active");const script=[{text:"开始写",calls:[{id:"c1",name:"write_prose",arguments:{rel:"章节/正文/第009章.md",content:"Agent 写的第九章正文。"}}],finished:true},{text:"写完了",calls:[],finished:true}];const r=await window.__TAURI_INTERNALS__.invoke("agent_run",{bookId:a.id,script});return JSON.stringify({stop:r.stop,rounds:r.rounds,calls:r.toolCalls,steps:r.steps.map(s=>s.tool+":"+(s.allowed?"放":"拒")+(s.code?":"+s.code:""))});})()',
  "agent-run-deny": '(async()=>{const a=await window.__TAURI_INTERNALS__.invoke("book_active");const script=[{text:"",calls:[{id:"c1",name:"write_prose",arguments:{rel:"审读/报告.json",content:"越权"}}],finished:true}];const r=await window.__TAURI_INTERNALS__.invoke("agent_run",{bookId:a.id,script});return JSON.stringify({stop:r.stop,calls:r.toolCalls,steps:r.steps.map(s=>s.tool+":"+(s.allowed?"放":"拒")+":"+(s.code||""))});})()',
  "read-ch009": '(async()=>{const a=await window.__TAURI_INTERNALS__.invoke("book_active");try{const r=await window.__TAURI_INTERNALS__.invoke("read_managed",{bookId:a.id,rel:"章节/正文/第009章.md"});return JSON.stringify({content:r.content,revision:r.revision.slice(0,8)});}catch(e){return "ERR:"+JSON.stringify(e);}})()',
  "context-assemble": '(async()=>{const r=await window.__novalContext([{id:"history",priority:6,text:"很长很长的历史".repeat(20),truncatable:false},{id:"instruction",priority:0,text:"你是编辑",truncatable:false},{id:"prev-tail",priority:2,text:("前文内容。"+"中".repeat(200)),truncatable:true}],80,"|");return JSON.stringify({used:r.usedChars,budget:r.budget,decisions:r.decisions.map(d=>d.id+":"+(d.taken?"取":"跳")+":"+d.chars)});})()',
  "decide-agent-finalize": '(async()=>{const r=await window.__TAURI_INTERNALS__.invoke("agent_decide",{request:{actor:"agent",tool:"finalize"}});return JSON.stringify({allowed:r.allowed,code:r.code,zone:r.audit.zone});})()',
  "decide-agent-write": '(async()=>{const r=await window.__TAURI_INTERNALS__.invoke("agent_decide",{request:{actor:"agent",tool:"write_prose",path:"章节/正文/第001章.md"}});return JSON.stringify({allowed:r.allowed,zone:r.audit.zone});})()',
  "decide-agent-evidence": '(async()=>{const r=await window.__TAURI_INTERNALS__.invoke("agent_decide",{request:{actor:"agent",tool:"write_prose",path:"审读/报告.json"}});return JSON.stringify({allowed:r.allowed,code:r.code});})()',
  "gate-compute": '(async()=>{const r=await window.__TAURI_INTERNALS__.invoke("gate_compute",{input:{chapter:1,outline:{wordTarget:{min:10,max:9999},hook:{question:"他会回头吗"}},proseText:"正文正文正文正文正文",env:{}}});return JSON.stringify({main:r.summary.mainGatesPassed,blocking:r.summary.blocking,pending:r.gates.flatMap(g=>g.items).filter(i=>i.verdict==="pending").length});})()',
  "readiness-agent": '(async()=>{const r=await window.__TAURI_INTERNALS__.invoke("readiness_finalize",{input:{chapter:1,phase:null,prereq:null,gate:null,report:null,currentRevision:null},actor:"agent"});return JSON.stringify({ok:r.ok,code:r.code});})()',
  "chip-text": 'document.querySelector(".agent-chip") ? document.querySelector(".agent-chip").textContent : "NO_CHIP"',
  "agent-deny-path": '(async()=>await window.__novalAgentTool("read_chapter","审读/报告.json"))()',
  "sandbox-prepare": '(async()=>await window.__TAURI_INTERNALS__.invoke("sandbox_prepare",{runId:"run-sb1"}))()',
  "worker-prepare": '(async()=>await window.__TAURI_INTERNALS__.invoke("worker_prepare",{runId:"run-probe"}))()',
  "stale-epoch-write": '(async()=>{const a=await window.__TAURI_INTERNALS__.invoke("book_active");try{await window.__TAURI_INTERNALS__.invoke("write_managed",{bookId:a.id,rel:"章节/正文/第001章.md",content:"旧 epoch 写入",baseRevision:null,epoch:a.epoch-1,force:false});return "WROTE_UNEXPECTEDLY";}catch(e){return "REJECTED:"+JSON.stringify(e);}})()',
  "versions-call": '(async()=>await window.__TAURI_INTERNALS__.invoke("book_versions"))()',
  "rollback-buttons": '[...document.querySelectorAll("button")].map(b=>b.textContent.trim()).filter(t=>t.startsWith("回滚"))',
  "rollback-click": '[...document.querySelectorAll("button")].filter(b=>b.textContent.trim().startsWith("回滚"))[0]?.click()',
  "textarea-value": 'document.querySelector("textarea").value.slice(-40)',
  "has-textarea": 'document.querySelector("textarea") ? "HAS_TEXTAREA" : document.body.innerText.slice(0,200)',
  "write": '[...document.querySelectorAll("button")].find((b) => b.textContent.includes("写第"))?.click()',
  "edit": '(() => { const t = document.querySelector("textarea"); t.value = t.value + " 新增一句。"; t.dispatchEvent(new Event("input", { bubbles: true })); return t.value.length; })()',
  "save": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "保存")?.click()',
  "load-disk": '[...document.querySelectorAll("button")].find((b) => b.textContent.includes("载入磁盘版本"))?.click()',
  "chapter": 'document.querySelectorAll(".rail-item")[3]?.click()',
  "submit": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "送审")?.click()',
  "rungate": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "跑门禁")?.click()',
  "submit-l4": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "送审 L4")?.click()',
  "approve-l4": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "批准 L4")?.click()',
  "open-shelf": 'document.querySelector("[aria-label=\'书架\']")?.click()',
  "open-create": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "新建书")?.click()',
  "fill-create": '(() => { const t = document.querySelector(".create-input"); t.value = "空书测试"; t.dispatchEvent(new Event("input", { bubbles: true })); return t.value; })()',
  "save-create": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "创建")?.click()',
  "pack-export": '(async()=>{const p="C:/Users/Hanes/NovalStudio/b4.noval.zip";await window.__TAURI_INTERNALS__.invoke("pack_export",{path:p});return await window.__TAURI_INTERNALS__.invoke("pack_inspect",{path:p});})()',
  "pack-import": '(async()=>{const p="C:/Users/Hanes/NovalStudio/b4.noval.zip";return await window.__TAURI_INTERNALS__.invoke("pack_import",{path:p});})()',
  "search-open": 'document.querySelector("[title=\'搜索\']")?.click()',
  "search-fill": '(() => { const t = document.querySelector(".search-input"); t.value = "旧钟"; t.dispatchEvent(new Event("input", { bubbles: true })); return t.value; })()',
  "search-empty": '(() => { const t = document.querySelector(".search-input"); t.value = "不存在的词"; t.dispatchEvent(new Event("input", { bubbles: true })); return t.value; })()',
  "search-first": 'document.querySelector(".search-hit")?.click()',
  "confirm-cognition": 'document.querySelector(".cognition-row input")?.click()',
  "finalize": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "定稿")?.click()',
  "open-import": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "导入审读")?.click()',
  "fill-import": '(() => { const rev = document.querySelector(".chapter")?.dataset.revision || ""; const t = document.querySelector(".modal-text"); t.value = JSON.stringify({ conclusion: "pass", scope: { from: 1, to: 3 }, revisions: [rev] }); t.dispatchEvent(new Event("input", { bubbles: true })); return t.value; })()',
  "save-import": '[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "保存报告")?.click()',
};
const raw = process.argv[3] || "";
const expression = actions[raw] || raw;
const targets = await CDP.List({ port });
const target =
  targets.find((t) => t.type === "page" && (t.url.includes("5173") || t.url.includes("1420"))) ||
  targets.find((t) => t.type === "page");
if (!target) {
  console.error("no page target");
  process.exit(1);
}
const client = await CDP({ port, target: target.id });
const { Runtime } = client;
const result = await Runtime.evaluate({ expression, awaitPromise: true, returnByValue: true });
console.log(JSON.stringify(result.result.value ?? result.result.description ?? null));
await client.close();
