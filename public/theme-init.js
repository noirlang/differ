(function () {
  var key = 'differ-theme';
  var stored = null;
  try {
    stored = localStorage.getItem(key);
  } catch (_) {}
  var theme =
    stored === 'light' || stored === 'dark'
      ? stored
      : window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches
        ? 'light'
        : 'dark';
  document.documentElement.dataset.theme = theme;
  document.documentElement.style.colorScheme = theme;
})();
