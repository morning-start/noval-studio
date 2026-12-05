// 原型自检。跑法：node design/_audit.js
//
// 查六件事：
//   1. 图标引用、页内跳转、编码、脚本挂载
//   2. 与 app.css 逐字重复的规则（抄一份就多一处要同步的地方）
//   3. 硬编码颜色（颜色只走 tokens.css —— 原则 21）
//   4. 每个动作区至多一个 primary（原则 24）
//   5. 归属标签与权限面板（「你写 / Agent 写」—— 原则 22）
//   6. 书路径得跟 book-init.mjs 实际落盘的一致
//
// 这里查的是 `design/` 这份**设计稿**（长什么样）。真实前端 `kernel/ui/` 有
// 一份平行的 `kernel/ui/_audit.mjs`，查的是「接没接上」；其中硬编码颜色 /
// primary 数量 / 浮动控件 / 死链 / 图标五条**故意用同一套判据** ——
// 不然设计稿过了、实现不过，没人知道该信哪个。
//
// 两份都由 `cd kernel && npm run audit` 一起跑。
const fs = require('fs');
const path = require('path');

const dir = __dirname;
const files = fs.readdirSync(dir).filter((f) => f.endsWith('.html'));
const sprite = fs.readFileSync(path.join(dir, 'icons.svg'), 'utf8');
const symbols = new Set([...sprite.matchAll(/<symbol[^>]*id="([^"]+)"/g)].map((m) => m[1]));
const htmls = new Set(files);

/* app.css 里已经定义过的规则 —— 各屏不该再抄一份 */
function rules(css) {
  const out = new Set();
  const clean = css.replace(/\/\*[\s\S]*?\*\//g, '');
  for (const m of clean.matchAll(/([^{}@]+)\{([^{}]*)\}/g)) {
    const sel = m[1].trim().replace(/\s+/g, ' ');
    const body = m[2].trim().replace(/\s+/g, ' ');
    if (sel && body) out.add(sel + '{' + body + '}');
  }
  return out;
}
const appRules = rules(fs.readFileSync(path.join(dir, 'app.css'), 'utf8'));

/* book-init.mjs 实际落盘的东西 —— 原型里写的路径只能是这些的变体 */
const BOOK_ROOTS = ['设定', '大纲', '章节', '账本', '门禁', '审读报告', 'versions', '追踪'];
const BOOK_FILES = ['立意.md', '账本/lexicon.json', '账本/伏笔.json', '账本/风格基线.json'];
const BOOK_OK = new Set([
  '设定/world-graph.json', '设定/cards', '大纲/卷纲.md', '大纲/事件链', '大纲/事件链/卷1.json',
  '章节/章纲', '章节/正文', '账本/摘要', '账本/候选', '账本/摘要/第001章.json',
  '审读报告/批注', '审读报告/报告.json',
  '追踪/audit.jsonl', '追踪/上下文.md', '追踪/体检.json', '追踪/体检报告.md'
]);

/* 归属措辞：边界靠结构，不靠标签 */
const OWNERSHIP = [
  [/你批/, '「你批」'],
  [/由\s*Agent/, '「由 Agent」'],
  [/Agent 写/, '「Agent 写」'],
  [/你写/, '「你写」'],
  [/权限矩阵/, '权限矩阵面板']
];

let bad = 0;
for (const f of files) {
  const buf = fs.readFileSync(path.join(dir, f));
  const raw = buf.toString('utf8');
  const problems = [];

  if (buf[0] === 0xef && buf[1] === 0xbb && buf[2] === 0xbf) problems.push('BOM');
  const fffd = (raw.match(/�/g) || []).length;
  if (fffd) problems.push(`${fffd} 个替换字符`);

  // 图标
  const used = [...raw.matchAll(/icons\.svg#([\w-]+)/g)].map((m) => m[1]);
  const missing = [...new Set(used)].filter((id) => !symbols.has(id));
  if (missing.length) problems.push(`缺图标: ${missing.join(', ')}`);

  // 跳转
  const links = [...raw.matchAll(/href="(?!https?:|#|icons\.svg|mailto:)([^"]+)"/g)].map((m) => m[1]);
  const deadLinks = [...new Set(links)].filter((h) => {
    const clean = h.split('#')[0].split('?')[0];
    return clean && !htmls.has(clean) && !fs.existsSync(path.join(dir, clean));
  });
  if (deadLinks.length) problems.push(`死链: ${deadLinks.join(', ')}`);

  // 脚本
  if (!/ai-(dock|side)\.js/.test(raw)) problems.push('没挂 AI 面板脚本');
  // 主题必须在 <head> 里同步跑，defer 会先画一帧深色再跳浅色
  if (!/<script src="theme\.js"><\/script>/.test(raw)) problems.push('没在 head 里挂 theme.js（同步，不能 defer）');
  // 画幅标记：17 屏是同一个产品，不能有的带有的不带 —— 少一屏，
  // 设计工作台就会按默认画幅打开它，和其它屏不是一个窗口
  if (!/<meta name="dsh-design" content="[^"]+">/.test(raw)) problems.push('缺 dsh-design 画幅标记');

  // 注释掉的占位
  if (/TODO|FIXME|占位待补/.test(raw)) problems.push('残留 TODO');

  const style = (raw.match(/<style>([\s\S]*?)<\/style>/) || [, ''])[1];

  // 与 app.css 逐字重复的规则
  if (style) {
    const dup = [...rules(style)].filter((r) => appRules.has(r));
    if (dup.length) {
      const sels = dup.map((r) => r.split('{')[0]);
      problems.push(`${dup.length} 条与 app.css 逐字重复: ${sels.join(', ')}`);
    }

    // 硬编码颜色：颜色只走 tokens.css
    const hex = [...new Set([...style.matchAll(/#[0-9a-fA-F]{6}\b/g)].map((m) => m[0]))];
    const rgb = [...new Set([...style.matchAll(/rgba?\([^)]*\)/g)].map((m) => m[0]))];
    const colors = hex.concat(rgb);
    if (colors.length) problems.push(`硬编码颜色 ${colors.length} 处: ${colors.slice(0, 6).join(' ')}`);

    // 浮动控件：浮在内容上的按钮没有归属，用户会问「这个装在哪」。
    // 只有弹层、拖拽抓取条、画布本身、装饰伪元素、视觉隐藏的 checkbox 可以 absolute。
    const FLOAT_OK = [/::?before|::?after/, /^\.more-pop/, /^\.graph$/, /^\.sw input$/];
    const floats = [...style.matchAll(/([^{}]+)\{[^{}]*position:\s*(?:absolute|fixed)[^{}]*\}/g)]
      .map((m) => m[1].trim().replace(/\s+/g, ' '))
      .filter((sel) => !FLOAT_OK.some((re) => re.test(sel)));
    if (floats.length) problems.push(`浮动控件没进骨架: ${floats.join(', ')}`);
  }

  // 原则 24：每个动作区至多一个 primary
  const primary = (raw.match(/class="btn[^"]*\bprimary\b/g) || []).length;
  if (primary > 1) problems.push(`${primary} 个 primary（原则 24：一个动作区一个）`);

  // 正文与脚本里的措辞才算（CSS 注释不算）
  const body = raw.replace(/<style>[\s\S]*?<\/style>/g, '').replace(/<script>[\s\S]*?<\/script>/g, '');
  const owned = OWNERSHIP.filter(([re]) => re.test(body)).map(([, label]) => label);
  if (owned.length) problems.push(`归属标签: ${owned.join(' ')}`);

  // 书路径
  const paths = new Set();
  for (const m of body.matchAll(/[一-鿿][一-鿿A-Za-z0-9_.-]*(?:\/[一-鿿A-Za-z0-9_.*-]+)+/g)) {
    const p = m[0];
    const head = p.split('/')[0];
    if (!BOOK_ROOTS.includes(head) && !BOOK_FILES.includes(p)) continue;
    paths.add(p);
  }
  const badPaths = [...paths].filter((p) => {
    if (BOOK_OK.has(p) || BOOK_FILES.includes(p) || BOOK_ROOTS.includes(p)) return false;
    // 章号变体：章节/章纲/第010章.md、账本/摘要/第010章.json
    if (/^[^/]+\/[^/]+\/第\d{3}[^/]*\.(md|json)$/.test(p)) return false;
    // 门禁快照就是 门禁/第NNN章.json（docs/design 01 §二）
    if (/^门禁\/第\d{3}[^/]*\.(md|json)$/.test(p)) return false;
    return true;
  });
  if (badPaths.length) problems.push(`可疑书路径: ${badPaths.join(', ')}`);

  if (problems.length) {
    bad++;
    console.log(`${f}\n  - ${problems.join('\n  - ')}`);
  }
}

console.log(`\n图标库 ${symbols.size} 个；${files.length} 屏，${bad} 屏有问题。`);

// 文档也查一遍编码：README 曾经在一次批量替换里被截断成「默���」，
// 而那时候本脚本只看 .html —— 这类坏字不会报错，只会静悄悄留在文档里。
const docs = fs.readdirSync(dir).filter((f) => f.endsWith('.md'));
for (const f of docs) {
  const raw = fs.readFileSync(path.join(dir, f), 'utf8');
  const n = (raw.match(/\uFFFD/g) || []).length;
  if (n) console.log(`${f}\n  - ${n} 个替换字符（编码坏字）`);
}
const unused = [...symbols].filter(
  (id) => !files.some((f) => fs.readFileSync(path.join(dir, f), 'utf8').includes(`#${id}"`))
);
if (unused.length) console.log(`未被引用的图标（可留可删）：${unused.join(', ')}`);
