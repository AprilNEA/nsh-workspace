/** Mount a retained accessory pane once; the host owns menus, storage and chrome. */
function mountAccessories(id, root, api) {
  'use strict';
  if (id !== 'notes' && id !== 'calc') throw new Error('Unknown accessory: ' + id);
  if (root.dataset.accessoryMounted) return;
  const required = id === 'notes'
    ? ['read', 'write', 'save', 'download', 'close', 'about', 'toast', 'menu']
    : ['menu', 'about', 'toast'];
  required.forEach(function (name) {
    if (typeof api[name] !== 'function') throw new TypeError('Accessory API requires ' + name + '()');
  });
  const doc = root.ownerDocument;
  function element(tag, className, text) {
    const node = doc.createElement(tag);
    node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }
  function button(label, className, action) {
    const node = element('button', className, label);
    node.type = 'button';
    node.addEventListener('click', action);
    return node;
  }
  // XP controls respond instantly; popup motion and dismissal belong to the host.
  const bar = element('div', 'accessory-menubar');
  bar.setAttribute('role', 'toolbar');
  bar.setAttribute('aria-label', '菜单栏');
  const menuButtons = [];
  function menu(label, letter, items) {
    const node = button(label, 'accessory-menu', function () { api.menu(node, items()); });
    node.setAttribute('aria-haspopup', 'menu');
    node.dataset.mnemonic = letter;
    node.addEventListener('keydown', function (event) {
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        api.menu(node, items());
      } else if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
        event.preventDefault();
        const step = event.key === 'ArrowRight' ? 1 : -1;
        menuButtons[(menuButtons.indexOf(node) + step + menuButtons.length) % menuButtons.length].focus();
      }
    });
    menuButtons.push(node);
    bar.append(node);
  }
  root.addEventListener('keydown', function (event) {
    if (event.isComposing || !event.altKey || event.ctrlKey || event.metaKey) return;
    const node = menuButtons.find(function (item) { return item.dataset.mnemonic === event.key.toLowerCase(); });
    if (node) { event.preventDefault(); node.focus(); node.click(); }
  });
  root.classList.add(id === 'notes' ? 'xp-notes' : 'xp-calc');
  root.append(bar);

  if (id === 'notes') {
    const initial = api.read();
    if (typeof initial !== 'string') throw new TypeError('api.read() must return a string, including an empty string');
    const editor = element('textarea', 'notes-editor');
    editor.setAttribute('aria-label', '记事本正文');
    editor.spellcheck = false;
    editor.autocomplete = 'off';
    editor.wrap = 'off';
    editor.value = initial;
    editor.setSelectionRange(0, 0);
    const status = element('div', 'notes-status');
    let wrap = false;
    let showStatus = true;
    let saving = false;
    let history = [{ text: initial, start: 0, end: 0 }];
    let future = [];
    function snapshot() {
      return { text: editor.value, start: editor.selectionStart, end: editor.selectionEnd };
    }
    function caret() {
      const prefix = editor.value.slice(0, editor.selectionStart);
      const lines = prefix.split('\n');
      status.textContent = '第 ' + lines.length + ' 行，第 ' + (Array.from(lines[lines.length - 1]).length + 1) + ' 列';
      const current = history[history.length - 1];
      if (current.text === editor.value) {
        current.start = editor.selectionStart;
        current.end = editor.selectionEnd;
      }
    }
    function changed() {
      const current = history[history.length - 1];
      if (current.text !== editor.value) {
        history.push(snapshot());
        if (history.length > 200) history.shift();
        future = [];
        api.write(editor.value);
      }
      caret();
    }
    function restore(state) {
      editor.value = state.text;
      editor.focus();
      editor.setSelectionRange(state.start, state.end);
      api.write(editor.value);
      caret();
    }
    function undo() {
      if (history.length < 2) return;
      future.push(history.pop());
      restore(history[history.length - 1]);
    }
    function redo() {
      if (!future.length) return;
      const state = future.pop();
      history.push(state);
      restore(state);
    }
    function selectAll() { editor.focus(); editor.select(); caret(); }
    function removeSelection() {
      if (editor.selectionStart === editor.selectionEnd) return;
      editor.setRangeText('', editor.selectionStart, editor.selectionEnd, 'start');
      changed();
      editor.focus();
    }
    async function save() {
      if (saving) return;
      saving = true;
      try { await api.save(); }
      catch (error) { api.toast('保存失败，请重试'); }
      finally { saving = false; }
    }
    async function download() {
      try { await api.download(); }
      catch (error) { api.toast('下载失败，请重试'); }
    }
    menu('文件(F)', 'f', function () { return [
      { label: '保存(S)', shortcut: 'Ctrl+S / ⌘S', action: save, disabled: saving },
      { label: '下载为文本', action: download }, null,
      { label: '退出(X)', action: function () { api.close(); } }
    ]; });
    menu('编辑(E)', 'e', function () { return [
      { label: '撤销(U)', shortcut: 'Ctrl+Z / ⌘Z', action: undo, disabled: history.length < 2 },
      { label: '重做(R)', shortcut: 'Ctrl+Y / ⇧⌘Z', action: redo, disabled: !future.length }, null,
      { label: '删除(D)', action: removeSelection, disabled: editor.selectionStart === editor.selectionEnd },
      { label: '全选(A)', shortcut: 'Ctrl+A / ⌘A', action: selectAll }
    ]; });
    menu('格式(O)', 'o', function () { return [
      { label: '自动换行(W)', checked: wrap, action: function () {
        wrap = !wrap;
        editor.wrap = wrap ? 'soft' : 'off';
        editor.classList.toggle('is-wrapped', wrap);
        editor.focus();
      } }
    ]; });
    menu('查看(V)', 'v', function () { return [
      { label: '状态栏(S)', checked: showStatus, action: function () {
        showStatus = !showStatus;
        status.hidden = !showStatus;
      } }
    ]; });
    menu('帮助(H)', 'h', function () { return [
      { label: '关于记事本…', action: function () { api.about(); } }
    ]; });
    editor.addEventListener('beforeinput', function (event) {
      if (event.inputType === 'historyUndo' || event.inputType === 'historyRedo') {
        event.preventDefault();
        if (event.inputType === 'historyUndo') undo(); else redo();
      } else caret();
    });
    editor.addEventListener('input', changed);
    ['select', 'click', 'keyup'].forEach(function (name) { editor.addEventListener(name, caret); });
    root.addEventListener('keydown', function (event) {
      if (event.isComposing || !(event.ctrlKey || event.metaKey) || event.altKey) return;
      const key = event.key.toLowerCase();
      if (key === 's') { event.preventDefault(); save(); }
      else if (key === 'z') { event.preventDefault(); if (event.shiftKey) redo(); else undo(); }
      else if (key === 'y') { event.preventDefault(); redo(); }
      else if (key === 'a' && event.target === editor) { event.preventDefault(); selectAll(); }
    });
    root.append(editor, status);
    caret();
  } else {
    root.tabIndex = 0;
    root.setAttribute('aria-label', '标准计算器');
    const body = element('div', 'calc-body');
    const display = element('input', 'calc-display');
    display.type = 'text';
    display.readOnly = true;
    display.setAttribute('aria-label', '计算结果');
    const top = element('div', 'calc-clear-row');
    const memoryFlag = element('span', 'calc-memory');
    memoryFlag.setAttribute('aria-label', '内存为空');
    const keys = element('div', 'calc-keys');
    keys.setAttribute('role', 'group');
    keys.setAttribute('aria-label', '计算按键');
    let entry = '0';
    let accumulator = null;
    let operator = null;
    let fresh = true;
    let waiting = false;
    let lastOperator = null;
    let lastOperand = null;
    let memory = 0;
    let hasMemory = false;
    let failed = false;
    function render() {
      display.value = entry;
      memoryFlag.textContent = hasMemory ? 'M' : '';
      memoryFlag.setAttribute('aria-label', hasMemory ? '内存中有数值' : '内存为空');
    }
    function result(value) {
      if (!Number.isFinite(value)) {
        entry = '错误'; failed = true; operator = null; accumulator = null;
        lastOperator = null; lastOperand = null;
        api.toast('无法完成计算，请按 C 清除');
      } else entry = String(Number(value.toPrecision(12)));
      fresh = true;
    }
    function calculate(left, op, right) {
      if (op === '+') return left + right;
      if (op === '-') return left - right;
      if (op === '*') return left * right;
      return right === 0 ? NaN : left / right;
    }
    function clear() {
      entry = '0'; accumulator = null; operator = null; fresh = true;
      waiting = false;
      lastOperator = null; lastOperand = null; failed = false;
    }
    function command(key) {
      if (key === 'C') clear();
      else if (key === 'CE') { entry = '0'; fresh = true; waiting = false; failed = false; }
      else if (/^[0-9.]$/.test(key)) {
        if (failed) clear();
        if (fresh) { entry = key === '.' ? '0.' : key; fresh = false; }
        else if (key === '.') { if (!entry.includes('.') && !/e/i.test(entry)) entry += '.'; }
        else if (entry.replace(/[^0-9]/g, '').length < 12) entry = entry === '0' ? key : entry + key;
        waiting = false;
        lastOperator = null; lastOperand = null;
      } else if (key === 'MC') { memory = 0; hasMemory = false; }
      else if (key === 'MR') { entry = String(memory); fresh = true; waiting = false; failed = false; }
      else if (!failed) {
        const value = Number(entry);
        if (key === 'MS' || key === 'M+') {
          const next = key === 'MS' ? value : memory + value;
          if (Number.isFinite(next)) { memory = next; hasMemory = true; fresh = true; }
          else api.toast('内存数值超出范围');
        } else if (key === 'Backspace') {
          if (!fresh && !/e/i.test(entry)) {
            entry = entry.slice(0, -1);
            if (entry === '' || entry === '-') entry = '0';
          }
        } else if (key === 'sign') {
          if (value !== 0) entry = entry.startsWith('-') ? entry.slice(1) : '-' + entry;
          waiting = false;
        } else if (key === 'sqrt' || key === 'reciprocal' || key === '%') {
          waiting = false;
          if (key === 'sqrt') result(value < 0 ? NaN : Math.sqrt(value));
          else if (key === 'reciprocal') result(value === 0 ? NaN : 1 / value);
          else result(operator === '+' || operator === '-' ? accumulator * value / 100 : value / 100);
        }
        else if (/^[+*/-]$/.test(key)) {
          if (operator && !waiting) result(calculate(accumulator, operator, value));
          if (!failed) { accumulator = Number(entry); operator = key; fresh = true; waiting = true; lastOperator = null; }
        } else if (key === '=') {
          if (operator) {
            lastOperand = waiting ? accumulator : value;
            lastOperator = operator;
            result(calculate(accumulator, operator, lastOperand));
            operator = null; accumulator = null; waiting = false;
          } else if (lastOperator) result(calculate(value, lastOperator, lastOperand));
        }
      }
      render();
    }
    menu('编辑(E)', 'e', function () { return [
      { label: '退格', shortcut: 'Backspace', action: function () { command('Backspace'); } },
      { label: '清除当前输入', shortcut: 'Delete', action: function () { command('CE'); } },
      { label: '全部清除', shortcut: 'Esc', action: function () { command('C'); } }
    ]; });
    menu('帮助(H)', 'h', function () { return [
      { label: '键盘操作', action: function () { api.toast('数字和 + − * / 运算，Enter 等于，Esc 清除，F9 正负号'); } },
      { label: '关于计算器…', action: function () { api.about(); } }
    ]; });
    top.append(memoryFlag);
    [['退格', 'Backspace'], ['CE', 'CE'], ['C', 'C']].forEach(function (item) {
      const node = button(item[0], 'calc-button calc-clear', function () { command(item[1]); });
      node.title = item[0] === '退格' ? '退格 (Backspace)' : item[0] === 'CE' ? '清除当前输入 (Delete)' : '全部清除 (Esc)';
      top.append(node);
    });
    const layout = [
      ['MC', 'MC', '清除内存'], ['7', '7'], ['8', '8'], ['9', '9'], ['÷', '/'], ['sqrt', 'sqrt', '平方根'],
      ['MR', 'MR', '读取内存'], ['4', '4'], ['5', '5'], ['6', '6'], ['×', '*'], ['%', '%', '百分比'],
      ['MS', 'MS', '存入内存'], ['1', '1'], ['2', '2'], ['3', '3'], ['−', '-'], ['1/x', 'reciprocal', '倒数'],
      ['M+', 'M+', '累加到内存'], ['0', '0'], ['+/−', 'sign', '切换正负号'], ['.', '.'], ['+', '+'], ['=', '=', '等于']
    ];
    layout.forEach(function (item, index) {
      const node = button(item[0], 'calc-button ' + (index % 6 === 0 ? 'calc-memory-key' : /^[0-9.]$/.test(item[1]) ? 'calc-digit' : 'calc-operation'), function () { command(item[1]); });
      if (item[2]) { node.setAttribute('aria-label', item[2]); node.title = item[2]; }
      keys.append(node);
    });
    root.addEventListener('keydown', function (event) {
      if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey || bar.contains(event.target)) return;
      const map = { Enter: '=', Escape: 'C', Delete: 'CE', Backspace: 'Backspace', F9: 'sign', ',': '.', '=': '=' };
      const key = map[event.key] || (/^[0-9.+*/%\-]$/.test(event.key) ? event.key : null);
      if (key) { event.preventDefault(); command(key); }
    });
    body.append(display, top, keys);
    root.append(body);
    render();
  }
  root.dataset.accessoryMounted = id;
}
