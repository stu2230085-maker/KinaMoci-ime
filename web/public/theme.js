// 描く前に色を決める(ちらつかせないため、HTML から直接読み込む)。選ぶところは src/lib/theme.ts
try {
  const theme = localStorage.getItem('kinamoci-theme')
  if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme
} catch {
  // 保存した値を読めないブラウザでは、自動のまま
}
