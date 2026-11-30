// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 EON contributors

// The overlay: suggestions while the address is being typed (the bar keeps the keyboard),
// and the command bar (this view has the keyboard). The browser hands it what to show
// with `eonOverlay`.
'use strict';

const $ = (id) => document.getElementById(id);

async function cmd(op, args = {}) {
  try {
    const r = await fetch('https://ui.eon.invalid/cmd?c=' +
      encodeURIComponent(JSON.stringify(Object.assign({ op }, args))));
    return await r.json();
  } catch (_) {
    return null;
  }
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function icon(name) {
  const img = document.createElement('img');
  img.src = 'icons/' + name + '.svg';
  img.alt = '';
  return img;
}

let mode = 'none';
// The index into `shown` of each row that can be chosen (menus have separators, a page's
// drop-down has group headings and disabled options).
const choosable = () => shown.map((s, i) => (s.sep || s.group || s.disabled ? -1 : i)).filter((i) => i >= 0);
// A page's own control: answered to the browser, which hands the answer to the page.
const pageControl = () => mode === 'choices' || mode === 'context' || mode === 'dialog';
let dialogKind = 'alert';
let all = [];
let shown = [];
let selected = 0;

function done(focus) {
  mode = 'none';
  cmd('closeOverlay', { focusPage: focus !== 'chrome' });
}

function answer(a) {
  mode = 'none';
  cmd('control', a);
}

async function run(item) {
  if (mode === 'choices' || mode === 'context') {
    if (!item.disabled && !item.group && !item.sep) answer({ pick: item.id });
    return;
  }
  // "Command bar" from the menu: the command bar takes the menu's place.
  if (item.run && item.run.op === 'palette') {
    cmd('palette');
    return;
  }
  if (mode === 'suggest') {
    done('page');
    cmd('go', { text: item.go });
    return;
  }
  const focus = item.focus;
  if (item.run) await cmd(item.run.op, item.run);
  else if (item.go) await cmd('go', { text: item.go });
  done(focus);
}

function render() {
  const list = $('list');
  list.textContent = '';
  if (!shown.length) {
    list.appendChild(el('li', 'empty', 'Nothing matches.'));
    return;
  }
  shown.forEach((s, i) => {
    if (s.sep) {
      list.appendChild(el('li', 'sep'));
      return;
    }
    if (s.group) {
      list.appendChild(el('li', 'group', s.title));
      return;
    }
    const li = el('li', i === selected ? 'sel' : '');
    if (s.disabled) li.classList.add('dis');
    if (s.indent) li.classList.add('indent');
    if (s.selected) li.classList.add('chosen');
    li.setAttribute('role', 'option');
    li.setAttribute('aria-selected', String(i === selected));
    if (mode === 'suggest') {
      li.appendChild(icon(s.kind === 'search' ? 'search' : s.kind === 'url' ? 'url' : 'clock'));
      li.appendChild(el('span', 't', s.title));
      li.appendChild(el('span', 'u', s.detail));
    } else if (mode === 'choices' || mode === 'context') {
      li.appendChild(el('span', 'u t', s.title));
      li.setAttribute('role', mode === 'context' ? 'menuitem' : 'option');
      if (s.selected) li.setAttribute('aria-selected', 'true');
    } else {
      if (mode !== 'menu') li.appendChild(icon(s.go ? 'search' : 'arrow'));
      li.appendChild(el('span', 'u t', s.title));
      if (s.hint) li.appendChild(el(mode === 'menu' ? 'span' : 'kbd', mode === 'menu' ? 'hint' : '', s.hint));
      li.setAttribute('role', mode === 'menu' ? 'menuitem' : 'option');
    }
    li.addEventListener('mousedown', (e) => { e.preventDefault(); run(s); });
    list.appendChild(li);
  });
  const sel = list.children[selected];
  if (sel && sel.scrollIntoView) sel.scrollIntoView({ block: 'nearest' });
}

function filter() {
  const q = $('q').value.trim().toLowerCase();
  const words = q.split(/\s+/).filter(Boolean);
  shown = all.filter((c) => words.every((w) => c.title.toLowerCase().includes(w)));
  if (q) shown.push({ title: 'Search or go to “' + $('q').value.trim() + '”', go: $('q').value.trim() });
  selected = 0;
  render();
}

window.eonOverlay = (c) => {
  mode = c.mode;
  for (const m of ['palette', 'menu', 'choices', 'context', 'dialog']) document.body.classList.toggle(m, mode === m);
  $('list').setAttribute('role', mode === 'menu' ? 'menu' : 'listbox');
  if (mode === 'suggest') {
    all = c.items || [];
    shown = all;
    selected = c.selected;
    render();
  } else if (mode === 'palette') {
    all = c.commands || [];
    $('q').value = '';
    filter();
    $('q').focus();
  } else if (mode === 'menu' || mode === 'context') {
    all = c.items || [];
    shown = all;
    selected = choosable()[0] || 0;
    $('q').blur();
    render();
  } else if (mode === 'choices') {
    all = c.items || [];
    shown = all;
    const current = shown.findIndex((s) => s.selected);
    selected = current >= 0 ? current : choosable()[0] || 0;
    $('q').blur();
    render();
  } else if (mode === 'dialog') {
    dialogKind = c.kind;
    $('origin').textContent = (c.origin || 'This page') + ' says';
    $('message').textContent = c.message || '';
    $('answer').hidden = c.kind !== 'prompt';
    $('answer').value = c.value || '';
    $('cancel').hidden = c.kind === 'alert';
    if (c.kind === 'prompt') { $('answer').focus(); $('answer').select(); } else $('ok').focus();
  }
};

$('ok').addEventListener('click', () => answer({ ok: true, value: $('answer').value }));
$('cancel').addEventListener('click', () => answer({ cancel: true }));

$('q').addEventListener('input', filter);
document.addEventListener('keydown', (e) => {
  if (mode === 'dialog') {
    if (e.key === 'Escape') { e.preventDefault(); answer(dialogKind === 'alert' ? { ok: true } : { cancel: true }); }
    else if (e.key === 'Enter') { e.preventDefault(); answer({ ok: true, value: $('answer').value }); }
    return;
  }
  if (mode !== 'palette' && mode !== 'menu' && !pageControl()) return;
  if (e.key === 'Escape') {
    e.preventDefault();
    if (pageControl()) answer({ cancel: true });
    else done('page');
  } else if (e.key === 'Enter') {
    e.preventDefault();
    if (shown[selected]) run(shown[selected]);
  } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    const rows = choosable();
    const n = rows.length || 1;
    const at = Math.max(0, rows.indexOf(selected));
    selected = rows[e.key === 'ArrowDown' ? (at + 1) % n : (at - 1 + n) % n] || 0;
    render();
  }
});
