import { useSyncExternalStore } from 'react'

export type Theme = 'auto' | 'light' | 'dark'

/** public/theme.js と同じ名前にする */
const STORAGE_KEY = 'kinamoci-theme'
const root = document.documentElement
const listeners = new Set<() => void>()

const current = () => root.dataset['theme'] as Theme

function apply(theme: Theme) {
  root.dataset['theme'] = theme
  listeners.forEach((listener) => listener())
}

// ほかのタブで変えたときも合わせる
window.addEventListener('storage', ({ key, newValue }) => {
  if (key === STORAGE_KEY) apply(newValue === 'light' || newValue === 'dark' ? newValue : 'auto')
})

export function setTheme(theme: Theme): void {
  apply(theme)
  try {
    localStorage.setItem(STORAGE_KEY, theme)
  } catch {
    // 保存できないブラウザでは、このページの間だけ効く
  }
}

export function useTheme(): Theme {
  return useSyncExternalStore((listener) => {
    listeners.add(listener)
    return () => listeners.delete(listener)
  }, current)
}
