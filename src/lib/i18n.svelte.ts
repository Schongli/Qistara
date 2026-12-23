// The interface's language. English is the source: each text is its own key, and one a dictionary doesn't have stays
// English. `tx` reads the language as state, so what shows changes with it at once.
import id from './id'

export type Language = 'en' | 'id'
const WORDS: Record<Language, Record<string, string>> = { en: {}, id }

/** The system's language, if Qistara speaks it. */
export const systemLanguage = (): Language => (typeof navigator !== 'undefined' && /^(id|in)\b/i.test(navigator.language) ? 'id' : 'en')
export const lang = $state({ now: systemLanguage() })

/** A text in the interface's language. `{0}`, `{1}`… stand for what follows: tx('{0} of {1} found', 3, 5). */
export const tx = (text: string, ...parts: unknown[]): string => {
  const said = WORDS[lang.now][text] ?? text
  return parts.length ? said.replace(/\{(\d)\}/g, (all, n: string) => (+n < parts.length ? String(parts[+n] ?? '') : all)) : said
}
