/** 主题系统：内置/自定义主题、显示模式（Light/Dark/System）、强调色应用。 */

export type Flavor = 'latte' | 'frappe' | 'macchiato' | 'mocha'
export type DisplayMode = 'light' | 'dark' | 'system'

export const FLAVORS: Flavor[] = ['latte', 'frappe', 'macchiato', 'mocha']

export const ACCENT_NAMES = [
  'rosewater',
  'flamingo',
  'pink',
  'mauve',
  'red',
  'maroon',
  'peach',
  'yellow',
  'green',
  'teal',
  'sky',
  'sapphire',
  'blue',
  'lavender',
] as const
export type AccentName = (typeof ACCENT_NAMES)[number]

/** Catppuccin 中性色（按用途）：背景/表面/覆盖层/文本层级。 */
export const NEUTRAL_COLORS = [
  'base',
  'mantle',
  'crust',
  'surface0',
  'surface1',
  'surface2',
  'overlay0',
  'overlay1',
  'overlay2',
  'text',
  'subtext0',
  'subtext1',
] as const
export type NeutralColor = (typeof NEUTRAL_COLORS)[number]
export type ThemeColors = Partial<Record<NeutralColor, string>>

export interface Theme {
  id: string
  name: string
  /** 主题的明暗模式（内置主题按 Catppuccin：Latte=light，其余=dark） */
  mode: 'light' | 'dark'
  flavor: Flavor
  /** 强调色：内置主题为 AccentName，自定义主题为十六进制字符串 */
  accents: (AccentName | string)[]
  /** 各用途中性色覆盖（十六进制）；缺省用 flavor 默认 */
  colors?: ThemeColors
  custom: boolean
}

export interface ThemeState {
  selectedThemeId: string
  accentIndex: number
  displayMode: DisplayMode
}

const BUILTIN_THEMES: Theme[] = [
  {
    id: 'latte',
    name: 'Latte',
    mode: 'light',
    flavor: 'latte',
    accents: [...ACCENT_NAMES],
    custom: false,
  },
  {
    id: 'frappe',
    name: 'Frappé',
    mode: 'dark',
    flavor: 'frappe',
    accents: [...ACCENT_NAMES],
    custom: false,
  },
  {
    id: 'macchiato',
    name: 'Macchiato',
    mode: 'dark',
    flavor: 'macchiato',
    accents: [...ACCENT_NAMES],
    custom: false,
  },
  {
    id: 'mocha',
    name: 'Mocha',
    mode: 'dark',
    flavor: 'mocha',
    accents: [...ACCENT_NAMES],
    custom: false,
  },
]

const THEMES_KEY = 'xindex-custom-themes'
const STATE_KEY = 'xindex-theme-state'

function defaultState(): ThemeState {
  return { selectedThemeId: 'mocha', accentIndex: 3, displayMode: 'system' }
}

export function loadCustomThemes(): Theme[] {
  try {
    const raw = localStorage.getItem(THEMES_KEY)
    if (!raw) return []
    const parsed = JSON.parse(raw) as Theme[]
    return Array.isArray(parsed) ? parsed.filter((theme) => theme?.custom) : []
  } catch {
    return []
  }
}

export function saveCustomThemes(themes: Theme[]): void {
  localStorage.setItem(THEMES_KEY, JSON.stringify(themes))
}

export function getTheme(id: string): Theme {
  const custom = loadCustomThemes().find((theme) => theme.id === id)
  if (custom) return custom
  return BUILTIN_THEMES.find((theme) => theme.id === id) ?? BUILTIN_THEMES[3]!
}

export function allThemes(custom: Theme[] = loadCustomThemes()): Theme[] {
  return [...BUILTIN_THEMES, ...custom]
}

export function loadThemeState(): ThemeState {
  try {
    const raw = localStorage.getItem(STATE_KEY)
    if (!raw) return defaultState()
    const parsed = JSON.parse(raw) as Partial<ThemeState>
    const state: ThemeState = {
      selectedThemeId:
        typeof parsed.selectedThemeId === 'string' ? parsed.selectedThemeId : 'mocha',
      accentIndex: typeof parsed.accentIndex === 'number' ? parsed.accentIndex : 3,
      displayMode:
        parsed.displayMode === 'light' || parsed.displayMode === 'dark'
          ? parsed.displayMode
          : 'system',
    }
    const theme = getTheme(state.selectedThemeId)
    if (!theme.accents[state.accentIndex]) state.accentIndex = 0
    return state
  } catch {
    return defaultState()
  }
}

export function saveThemeState(state: ThemeState): void {
  localStorage.setItem(STATE_KEY, JSON.stringify(state))
}

/** 根据显示模式解析实际 flavor：light 族仅 latte，dark 族为 frappe/macchiato/mocha。 */
export function resolveFlavor(flavor: Flavor, mode: DisplayMode): Flavor {
  const preferLight =
    mode === 'light' ||
    (mode === 'system' &&
      typeof window !== 'undefined' &&
      window.matchMedia('(prefers-color-scheme: light)').matches)
  if (preferLight) return 'latte'
  return flavor === 'latte' ? 'mocha' : flavor
}

export function applyAccent(accent: AccentName | string): void {
  const root = document.documentElement
  root.classList.remove(...ACCENT_NAMES.map((name) => `accent-${name}`))
  if (ACCENT_NAMES.includes(accent as AccentName)) {
    root.classList.add(`accent-${accent}`)
    root.style.removeProperty('--ctp-accent')
  } else {
    root.style.setProperty('--ctp-accent', accent)
  }
}

/** 应用当前主题：flavor class + dark class + 强调色。 */
export function applyTheme(): void {
  const state = loadThemeState()
  const theme = getTheme(state.selectedThemeId)
  const flavor = resolveFlavor(theme.flavor, state.displayMode)
  const root = document.documentElement
  root.classList.remove(...FLAVORS.map((name) => `theme-${name}`))
  root.classList.add(`theme-${flavor}`)
  root.classList.toggle('dark', flavor !== 'latte')
  const accent = theme.accents[state.accentIndex] ?? theme.accents[0]
  if (accent) applyAccent(accent)
  const colors = theme.colors ?? {}
  for (const color of NEUTRAL_COLORS) {
    const hex = colors[color]
    if (hex && /^#[0-9a-fA-F]{6}$/.test(hex)) {
      root.style.setProperty(`--${color}`, hex)
    } else {
      root.style.removeProperty(`--${color}`)
    }
  }
}

/** 初始化主题系统：立即应用并监听系统配色变化（system 模式跟随）。 */
export function initThemeSystem(): () => void {
  applyTheme()
  const media = window.matchMedia('(prefers-color-scheme: light)')
  const onChange = () => {
    if (loadThemeState().displayMode === 'system') applyTheme()
  }
  media.addEventListener('change', onChange)
  return () => media.removeEventListener('change', onChange)
}

/** 新增自定义主题。flavor 为主题色基础（light 仅 latte；dark 可选 frappe/macchiato/mocha）。 */
export function createCustomTheme(
  name: string,
  mode: 'light' | 'dark',
  flavor: Flavor,
  accents: string[],
  colors: ThemeColors = {},
): Theme {
  return {
    id: `custom-${Date.now()}`,
    name: name.trim() || '自定义主题',
    mode,
    flavor,
    accents: accents.filter((accent) => /^#[0-9a-fA-F]{6}$/.test(accent)),
    colors,
    custom: true,
  }
}
