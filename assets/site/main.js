const steps = document.querySelectorAll('.steps button');
const panels = document.querySelectorAll('.demo > div');
const sample = document.querySelector('#try');
const language = document.querySelector('#lang');
let zh = navigator.language.startsWith('zh');
let complete = false;
function renderSample() {
  sample.textContent = complete ? 'Saved ✓' : 'Continue →';
  sample.classList.toggle('done', complete);
}
steps.forEach((step, i) => step.addEventListener('click', () => {
  steps.forEach((button, j) => {
    button.setAttribute('aria-pressed', i === j);
    panels[j].hidden = i !== j;
  });
  complete = false;
  renderSample();
}));
sample.addEventListener('click', () => {
  complete = !complete;
  renderSample();
});
function translate() {
  document.documentElement.lang = zh ? 'zh-CN' : 'en';
  language.textContent = zh ? 'EN' : '中文';
  document.querySelectorAll('[data-zh]').forEach(el => {
    el.dataset.en ??= el.textContent;
    el.textContent = zh ? el.dataset.zh : el.dataset.en;
  });
}
language.addEventListener('click', () => {
  zh = !zh;
  translate();
});
translate();
