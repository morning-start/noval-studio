/* Noval Studio · AI 对话面板
   主栏底部常驻：输入条永远在（这是产品的主入口），线程可收起。
   这里只做演示交互 —— 发送、收起、⌘K、输入框自动高度、↑↓ 翻历史、应用 diff。
   真实实现时把 send() 换成流式接口，线程按 messages 渲染。 */
(function () {
  'use strict';

  /* 每屏带的上下文不同，面板跟着换 —— 让面板知道自己在看哪一块。
     数字以各屏正文为准：28 章 / 2,158 字 / 10 个实体 9 条边 / 142 条事实 /
     6 条未闭合批注。改数字时两边一起改。 */
  var CONTEXT = {
    shelf: '书架 · 3 本',
    flow: '流程 · 第 010 章 卡在门禁',
    overview: '潮汐纪年 · 全 28 章',
    writing: '第 010 章 · 2,158 字',
    chapter: '单章 · 第 010 章',
    outline: '卷纲 · 卷一 退潮',
    world: '世界图 · 10 个实体 9 条边',
    ledger: '账本 · 142 条事实',
    gates: '门禁 · 12 项检查',
    audit: '审计 · 今日 6 条',
    review: '审读 · 第 010 章',
    annotations: '批注 · 6 条未闭合',
    derivation: '推导 · 3 条待定',
    health: '体检 · 10 项指标',
    candidate: '盲评 · 第 010 章 双候选',
    phase: '层推进 · 第 010 章',
    init: '开书 · 新工作区',
    debook: '拆书 · 素材 24 篇',
    settings: '工作区 · 本地'
  };

  var page = (location.pathname.split('/').pop() || '').replace(/\.html?$/i, '');
  var context = CONTEXT[page] || '潮汐纪年';

  function icon(id, cls) {
    return '<svg class="i' + (cls ? ' ' + cls : '') + '" aria-hidden="true"><use href="icons.svg#' + id + '"/></svg>';
  }

  var THREAD = [
    '<article class="msg msg-user">',
    '  <div class="msg-meta">你 · 22:31</div>',
    '  <p>第 010 章那三处时间线对不上，按 A-1 方案改，只给我 diff。</p>',
    '</article>',

    '<article class="msg msg-ai">',
    '  <div class="msg-meta"><span class="ai-dot"></span>AI · 22:31</div>',
    '  <p>三处都落在「卯时」。改之前先跑了一遍门禁，确认不会带出新阻塞：</p>',
    '  <div class="tool">',
    '    <div class="tool-h">',
    '      ' + icon('i-gates'),
    '      <b>gate_report</b><span class="tool-arg">A/B/C/D</span>',
    '      <span class="spacer"></span>',
    '      <span class="tool-ok">5 通过 · 1 阻塞</span>',
    '      <span class="tool-t">1.2s</span>',
    '    </div>',
    '    <pre class="tool-out">第 010 章 · 卯时 · 3 处',
    '  › B-3  「改投黑帆」在世界图里还没有边</pre>',
    '  </div>',
    '  <ul class="ai-diff">',
    '    <li><span class="ln">3</span><span><del>天色将亮未亮</del> <ins>天光未亮</ins></span></li>',
    '    <li><span class="ln">9</span><span><del>天还没亮</del> <ins>天光未亮</ins></span></li>',
    '    <li><span class="ln">14</span><span><del>天将亮</del> <ins>天光未亮</ins></span></li>',
    '  </ul>',
    '  <div class="ai-cites">',
    '    <span class="cite">010-12</span><span class="cite">B-3</span><span class="cite">L-0098</span>',
    '  </div>',
    '  <div class="ai-acts">',
    '    <button class="btn primary xs" type="button" data-apply>应用 diff</button>',
    '    <button class="btn xs" type="button">看全文</button>',
    '    <button class="btn ghost xs" type="button">放弃</button>',
    '  </div>',
    '</article>',

    '<article class="msg msg-ai">',
    '  <div class="msg-meta"><span class="ai-dot"></span>AI · 22:32</div>',
    '  <p>「黑帆」那条要等世界图补上边才能过门禁。要我在 <b>世界图</b> 里先建一个待回写的边吗？建好之后第 010 章就能过。</p>',
    '</article>'
  ].join('\n');

  var HTML = [
    '<div class="ai-grip" role="separator" tabindex="0" aria-orientation="horizontal" aria-label="调整对话高度（拖动，或用上下方向键；双击回到默认）"></div>',
    '<header class="ai-head">',
    '  <span class="ai-mark">' + icon('i-spark') + '</span>',
    '  <div class="ai-id"><b>AI 对话</b><span class="ai-model">deepseek-v4 · 作家模式</span></div>',
    '  <span class="ai-ctx">' + icon('i-target') + '<span class="ai-ctx-t">' + context + '</span></span>',
    '  <span class="spacer"></span>',
    '  <button class="icon-btn" type="button" title="新对话">' + icon('i-plus') + '</button>',
    '  <button class="icon-btn ai-toggle" type="button" title="收起对话" aria-expanded="true">' + icon('i-chevron-down') + '</button>',
    '</header>',
    '<div class="ai-thread" aria-live="polite">' + THREAD + '</div>',
    '<footer class="ai-composer">',
    '  <div class="ai-input">',
    '    <textarea rows="1" placeholder="问这本书的任何事，或让我改……"></textarea>',
    '  </div>',
    '  <div class="ai-bar">',
    '    <button class="ai-chip" type="button" data-insert="@">' + icon('i-clip') + '@ 引用</button>',
    '    <button class="ai-chip" type="button" data-insert="/">' + icon('i-enter') + '/ 命令</button>',
    '    <span class="ai-hint">自动带上当前章节与世界状态 · ↑↓ 翻历史</span>',
    '    <span class="spacer"></span>',
    '    <kbd>⌘↵</kbd>',
    '    <button class="ai-send" type="button"><span class="ai-send-t">发送</span>' + icon('i-send') + '</button>',
    '  </div>',
    '</footer>'
  ].join('\n');

  var host = document.querySelector('main.main') || document.querySelector('.app');
  if (!host || document.querySelector('.ai-dock')) return;

  /* 页面可以让对话栏默认收起：<body data-ai="closed">。
     流程这类「一屏看完整条链」的页要的是高度；对话仍在，按 ⌘K 或点开就展开。 */
  var startClosed = document.body.getAttribute('data-ai') === 'closed';

  var dock = document.createElement('section');
  dock.className = 'ai-dock';
  dock.setAttribute('data-open', startClosed ? 'false' : 'true');
  dock.setAttribute('aria-label', 'AI 对话');
  dock.innerHTML = HTML;
  host.appendChild(dock);

  var thread = dock.querySelector('.ai-thread');
  var input = dock.querySelector('textarea');
  var toggle = dock.querySelector('.ai-toggle');
  var sendBtn = dock.querySelector('.ai-send');
  var grip = dock.querySelector('.ai-grip');

  /* ── 拖高度 ──────────────────────────────────────────────
     拖顶上那条抓取线改高度（向上变高）；键盘 ↑↓ 一次 16px、
     Shift 48px，Enter 回默认；双击也回默认。
     高度存 localStorage，17 屏之间来回切不会跳回去。 */
  var STORE_KEY = 'noval:ai-dock-h';
  var MIN_H = 156;

  function maxH() {
    var room = dock.parentElement ? dock.parentElement.clientHeight : window.innerHeight;
    return Math.max(MIN_H + 80, room - 232);
  }

  function defaultH() {
    return Math.min(Math.max(288, window.innerHeight * 0.38), 420);
  }

  function applyH(h) {
    var next = Math.round(Math.min(Math.max(h, MIN_H), maxH()));
    dock.style.setProperty('--ai-h', next + 'px');
    grip.setAttribute('aria-valuemin', String(MIN_H));
    grip.setAttribute('aria-valuemax', String(Math.round(maxH())));
    grip.setAttribute('aria-valuenow', String(next));
    return next;
  }

  function saveH(h) {
    try {
      localStorage.setItem(STORE_KEY, String(Math.round(h)));
    } catch (err) {
      /* 隐私模式 / 禁用存储：只影响记忆，不影响拖动 */
    }
  }

  function storedH() {
    try {
      return parseInt(localStorage.getItem(STORE_KEY) || '0', 10) || 0;
    } catch (err) {
      return 0;
    }
  }

  applyH(storedH() || defaultH());
  if (startClosed) {
    toggle.setAttribute('aria-expanded', 'false');
    toggle.title = '展开对话';
  }

  grip.addEventListener('pointerdown', function (e) {
    if (e.button !== 0) return;
    e.preventDefault();
    var startY = e.clientY;
    var startH = dock.getBoundingClientRect().height;
    try {
      grip.setPointerCapture(e.pointerId);
    } catch (err) {
      /* 合成事件 / 老浏览器拿不到指针：没捕获也能拖，只是移出抓取条会断 */
    }
    dock.setAttribute('data-resizing', 'true');
    document.body.style.cursor = 'row-resize';
    document.body.style.userSelect = 'none';

    function move(ev) {
      applyH(startH + (startY - ev.clientY));
    }
    function stop() {
      grip.removeEventListener('pointermove', move);
      grip.removeEventListener('pointerup', stop);
      grip.removeEventListener('pointercancel', stop);
      dock.removeAttribute('data-resizing');
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
      saveH(dock.getBoundingClientRect().height);
    }
    grip.addEventListener('pointermove', move);
    grip.addEventListener('pointerup', stop);
    grip.addEventListener('pointercancel', stop);
  });

  grip.addEventListener('dblclick', function () {
    saveH(applyH(defaultH()));
  });

  grip.addEventListener('keydown', function (e) {
    var step = e.shiftKey ? 48 : 16;
    var cur = dock.getBoundingClientRect().height;
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      saveH(applyH(cur + step));
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      saveH(applyH(cur - step));
    } else if (e.key === 'Enter') {
      e.preventDefault();
      saveH(applyH(defaultH()));
    }
  });

  /* 窗口变矮时把高度收回可用范围（收起状态是 auto，不动它）。
     回到存下来的值再夹一次，窗口变大不会一直矮着。 */
  window.addEventListener('resize', function () {
    if (dock.getAttribute('data-open') !== 'false') {
      applyH(storedH() || defaultH());
    }
  });

  function scrollToEnd() {
    thread.scrollTop = thread.scrollHeight;
  }

  function autosize() {
    input.style.height = 'auto';
    input.style.height = Math.min(input.scrollHeight, 128) + 'px';
  }

  function open() {
    dock.setAttribute('data-open', 'true');
    toggle.setAttribute('aria-expanded', 'true');
    toggle.title = '收起对话';
  }

  function addUser(text) {
    var el = document.createElement('article');
    el.className = 'msg msg-user';
    el.innerHTML = '<div class="msg-meta">你 · 现在</div><p></p>';
    el.querySelector('p').textContent = text;
    thread.appendChild(el);
  }

  function addThinking() {
    var el = document.createElement('article');
    el.className = 'msg msg-ai';
    el.innerHTML =
      '<div class="msg-meta"><span class="ai-dot"></span>AI · 正在读第 010 章</div>' +
      '<span class="ai-thinking"><i></i><i></i><i></i></span>';
    thread.appendChild(el);
    return el;
  }

  function addReply() {
    var el = document.createElement('article');
    el.className = 'msg msg-ai';
    el.innerHTML =
      '<div class="msg-meta"><span class="ai-dot"></span>AI · 现在</div>' +
      '<p>收到。「黑帆」这条边现在还是<b>待回写</b>，只改正文过不了门禁。</p>' +
      '<p>两条路：先在世界图补一条边（约 2 分钟），或者先按 diff 改正文、把门禁留到下次。</p>' +
      '<div class="ai-cites"><span class="cite">B-3</span><span class="cite">gate_report</span></div>' +
      '<div class="ai-acts">' +
      '<button class="btn primary xs" type="button">去世界图建边</button>' +
      '<button class="btn xs" type="button">只改正文</button>' +
      '</div>';
    thread.appendChild(el);
  }

  /* ── 历史栈 ──────────────────────────────────────────────
     发过什么就记得什么，像终端那样 ↑ 往上、↓ 往下。只存用户自己
     发出去的原文（AI 回复、系统消息都不进栈）；翻出来的历史只在
     输入框里改，除非再按一次发送，否则不回写栈里的那一条。
     最多 50 条，最旧的 shift() 掉，原型跑久了也不涨内存。 */
  var HISTORY_MAX = 50;
  var history = [];
  var histAt = -1; /* -1 = 正在打草稿（没在翻历史）；其余是 history 的下标 */
  var draft = '';  /* 第一次按 ↑ 之前输入框里的内容，可能是空字符串 */

  function remember(text) {
    history.push(text);
    if (history.length > HISTORY_MAX) history.shift();
    histAt = -1;
    draft = '';
  }

  /* 光标落在第几行（0 起）：光标前面有几个换行就是第几行。
     多行输入时 ↑↓ 先走光标，撞到首行 / 末行才轮到历史。 */
  function lineOf(pos) {
    return input.value.slice(0, pos).split('\n').length - 1;
  }

  /* 填进输入框并把光标放到末尾 —— 再按 ↑ 就是从这一条的末行开始走 */
  function fill(text) {
    input.value = text;
    autosize();
    input.setSelectionRange(text.length, text.length);
  }

  function send() {
    if (busyTimer) return;
    var text = input.value.trim();
    if (!text) return;
    addUser(text);
    remember(text);
    /* 清空即清掉光标（空框里只有一个位置，也就是底部），
       历史游标由 remember() 放回「草稿」状态 */
    input.value = '';
    autosize();
    scrollToEnd();
    var thinking = addThinking();
    scrollToEnd();
    busy(thinking);
  }

  /* ── 生成中 / 取消 ───────────────────────────────────────
     生成期间发送键变「停止」；取消只撤掉这一轮，不落盘。
     这不只是动画：取消后书架、正文、审计都不该多出一条。 */
  var busyTimer = null;
  var busyEl = null;
  var sendT = dock.querySelector('.ai-send-t');

  function busy(thinking) {
    busyEl = thinking;
    sendT.textContent = '停止';
    sendBtn.classList.add('is-stop');
    sendBtn.title = '停止生成；这一轮不会写任何文件';
    busyTimer = setTimeout(function () {
      finish();
      if (thinking) thinking.remove();
      addReply();
      scrollToEnd();
    }, 900);
  }

  function finish() {
    if (busyTimer) clearTimeout(busyTimer);
    busyTimer = null;
    busyEl = null;
    sendT.textContent = '发送';
    sendBtn.classList.remove('is-stop');
    sendBtn.title = '';
  }

  function cancel() {
    if (!busyTimer) return;
    if (busyEl) busyEl.remove();
    finish();
    var el = document.createElement('article');
    el.className = 'msg msg-ai';
    el.innerHTML = '<div class="msg-meta"><span class="ai-dot"></span>已停止</div>' +
      '<p>这一轮取消了：没有写正文，也没有写审计。可以换个说法再来。</p>';
    thread.appendChild(el);
    scrollToEnd();
  }

  toggle.addEventListener('click', function () {
    var isOpen = dock.getAttribute('data-open') === 'true';
    dock.setAttribute('data-open', isOpen ? 'false' : 'true');
    toggle.setAttribute('aria-expanded', String(!isOpen));
    toggle.title = isOpen ? '展开对话' : '收起对话';
    if (!isOpen) input.focus();
  });

  dock.querySelectorAll('[data-insert]').forEach(function (chip) {
    chip.addEventListener('click', function () {
      input.value += chip.getAttribute('data-insert');
      open();
      input.focus();
      autosize();
    });
  });

  dock.querySelectorAll('[data-apply]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      btn.textContent = '已应用到第 010 章';
      btn.disabled = true;
    });
  });

  sendBtn.addEventListener('click', function () {
    if (busyTimer) {
      cancel();
      return;
    }
    send();
  });

  input.addEventListener('input', autosize);
  input.addEventListener('keydown', function (e) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
      return;
    }

    /* ↑↓ 翻历史。带修饰键的（Shift / Alt / ⌘）留给光标选择与系统；
       输入法组字中也不抢。 */
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    if (e.shiftKey || e.altKey || e.metaKey || e.ctrlKey || e.isComposing) return;

    var up = e.key === 'ArrowUp';
    /* 起止分开取：↑ 看选区头、↓ 看选区尾，这样选区跨行时两边都只走光标 */
    var line = lineOf(up ? input.selectionStart : input.selectionEnd);
    var lastLine = input.value.split('\n').length - 1;

    /* 还有行可走 —— 不拦，交给浏览器正常移动光标 */
    if (up ? line > 0 : line < lastLine) return;

    if (up) {
      if (!history.length) return;
      e.preventDefault();
      if (histAt === -1) {
        /* 从草稿进历史：先把正在打的东西存下来 */
        draft = input.value;
        histAt = history.length;
      }
      if (histAt > 0) histAt--; /* 到最早一条就停住，不绕回最新的 */
      fill(history[histAt]);
      return;
    }

    if (histAt === -1) return; /* 本来就在草稿上，↓ 没得翻 */
    e.preventDefault();
    histAt++;
    if (histAt >= history.length) {
      /* 越过最新一条：回到翻历史之前的草稿（空草稿就还原成空的） */
      histAt = -1;
      fill(draft);
      return;
    }
    fill(history[histAt]);
  });

  document.addEventListener('keydown', function (e) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      open();
      input.focus();
    }
  });
})();
