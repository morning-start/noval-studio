/**
 * Noval Studio · 主题开关
 *
 * 为什么要有这个文件：CSS 只认 `html[data-theme="dark"]` / `[data-theme="light"]`
 * 两个值，「跟随系统」是第三种**偏好**、不是第三种配色。把三选一的偏好解析成
 * 两个具体值放在一处，tokens.css 就不用把浅色那一大块写两遍（一遍给 `[data-theme=light]`、
 * 一遍给 `@media (prefers-color-scheme: light)`）——写两遍一定会漏改一处。
 *
 * 必须在 `<head>` 里**同步**加载（不要 defer）：晚一步就会先画一帧深色再跳浅色。
 */
(function () {
  'use strict';

  var KEY = 'noval:theme';
  var root = document.documentElement;
  var mq = window.matchMedia ? window.matchMedia('(prefers-color-scheme: light)') : null;

  function readPref() {
    // 默认深色：墨色书斋是这个产品的设计立场，不跟系统走。
    // 想跟随系统的人可以在设置里选「跟随系统」（存进 localStorage）。
    // `?theme=light|dark|system` 走一次性的地址参数，不写回 localStorage（截图与嵌入门用）。
    var q = new URLSearchParams(location.search).get('theme');
    if (q === 'dark' || q === 'light' || q === 'system') return q;
    try { return localStorage.getItem(KEY) || 'dark'; } catch (err) { return 'dark'; }
  }

  function resolve(pref) {
    if (pref === 'light' || pref === 'dark') return pref;
    return mq && mq.matches ? 'light' : 'dark';
  }

  function apply(pref) {
    var resolved = resolve(pref);
    root.setAttribute('data-theme', resolved);
    // 让「跟随系统」在系统配色变了之后跟着变；不在系统偏好上就别多跑
    if (mq) {
      if (pref === 'system') {
        try { mq.addEventListener('change', onSystemChange); } catch (err) { mq.addListener(onSystemChange); }
      } else {
        try { mq.removeEventListener('change', onSystemChange); } catch (err) { mq.removeListener(onSystemChange); }
      }
    }
    return resolved;
  }

  function onSystemChange() {
    if (readPref() === 'system') apply('system');
  }

  /** 设置偏好；pref 只有 dark / light / system 三个值 */
  function set(pref) {
    if (pref !== 'dark' && pref !== 'light' && pref !== 'system') return get();
    try { localStorage.setItem(KEY, pref); } catch (err) { /* 无痕模式：只改当前页 */ }
    apply(pref);
    return get();
  }

  /** 当前状态：pref 是偏好（三选一），theme 是实际生效的（两选一） */
  function get() {
    return { pref: readPref(), theme: root.getAttribute('data-theme') || 'dark' };
  }

  // 首帧之前就定下来，避免闪一下
  apply(readPref());

  // 别的标签页改了主题，这边跟着变
  window.addEventListener('storage', function (e) {
    if (e.key === KEY) apply(e.newValue || 'system');
  });

  window.novalTheme = { get: get, set: set };
})();
