<script setup lang="ts">
import { computed, ref } from 'vue'
import { Globe, Monitor, Moon, Palette, Sun } from '@lucide/vue'
import { flavors } from '@catppuccin/palette'
import { cn } from '@/lib/utils'
import { ct } from '@/calendarI18n'
import { currentLanguageRef, LANGUAGES, setLanguage, t, type LanguageCode } from '@/i18n'
import {
  ACCENT_NAMES,
  allThemes,
  applyTheme,
  loadThemeState,
  saveThemeState,
  type AccentName,
  type DisplayMode,
  type Theme,
} from '@/themes'
import { Button } from './ui/button'
import { Popover, PopoverContent, PopoverTrigger } from './ui/popover'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from './ui/select'
import { Separator } from './ui/separator'

const themeState = ref(loadThemeState())
const themes = computed(() => allThemes())

const currentTheme = computed(
  () => themes.value.find((th) => th.id === themeState.value.selectedThemeId) ?? themes.value[3]!,
)

function updateState(partial: Partial<typeof themeState.value>) {
  themeState.value = { ...themeState.value, ...partial }
  saveThemeState(themeState.value)
  applyTheme()
}

function setMode(mode: DisplayMode) {
  updateState({ displayMode: mode })
}

function selectTheme(id: string) {
  const th = themes.value.find((entry) => entry.id === id)
  const accentIndex =
    th && th.accents[themeState.value.accentIndex] ? themeState.value.accentIndex : 0
  updateState({ selectedThemeId: id, accentIndex })
}

function selectAccent(index: number) {
  updateState({ accentIndex: index })
}

function accentHex(theme: Theme, accent: AccentName | string): string {
  if (ACCENT_NAMES.includes(accent as AccentName)) {
    return flavors[theme.flavor].colors[accent as AccentName].hex
  }
  return accent
}

function onLangChange(code: string) {
  setLanguage(code as LanguageCode)
}
</script>

<template>
  <Popover>
    <PopoverTrigger as-child>
      <Button variant="outline" size="sm" class="gap-1.5">
        <Palette class="size-3.5 text-primary" />
        <span class="hidden sm:inline">{{ ct('quickAppearance') }}</span>
      </Button>
    </PopoverTrigger>
    <PopoverContent align="end" class="w-80 space-y-3 p-3.5">
      <div class="space-y-1.5">
        <div class="flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
          <Globe class="size-3.5" />
          <span>{{ t('language') }}</span>
        </div>
        <Select :model-value="currentLanguageRef" @update:model-value="onLangChange">
          <SelectTrigger class="h-8 text-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem v-for="lang in LANGUAGES" :key="lang.value" :value="lang.value">
              {{ lang.label }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>

      <Separator />

      <div class="space-y-2">
        <span class="text-xs font-medium text-muted-foreground">{{ t('theme') }}</span>
        <div class="grid grid-cols-3 gap-1 rounded-lg bg-secondary p-1">
          <button
            v-for="item in [
              { id: 'light', icon: Sun, label: t('displayLight') },
              { id: 'dark', icon: Moon, label: t('displayDark') },
              { id: 'system', icon: Monitor, label: t('displaySystem') },
            ] as const"
            :key="item.id"
            type="button"
            :class="
              cn(
                'flex items-center justify-center gap-1 rounded-md py-1 text-xs font-medium transition-colors cursor-pointer',
                themeState.displayMode === item.id
                  ? 'bg-background text-foreground shadow-xs'
                  : 'text-muted-foreground hover:text-foreground',
              )
            "
            @click="setMode(item.id)"
          >
            <component :is="item.icon" class="size-3.5" />
            <span>{{ item.label }}</span>
          </button>
        </div>

        <div class="grid grid-cols-2 gap-1.5">
          <button
            v-for="th in themes"
            :key="th.id"
            type="button"
            :class="
              cn(
                'flex items-center justify-between rounded-md border px-2.5 py-1.5 text-xs transition-colors cursor-pointer',
                themeState.selectedThemeId === th.id
                  ? 'border-primary bg-primary/15 text-foreground font-medium'
                  : 'border-border bg-background/60 text-muted-foreground hover:text-foreground hover:bg-accent',
              )
            "
            @click="selectTheme(th.id)"
          >
            <span class="truncate">{{ th.name }}</span>
            <span
              class="size-2.5 shrink-0 rounded-full border border-border"
              :style="{ background: flavors[th.flavor].colors.base.hex }"
            />
          </button>
        </div>
      </div>

      <div class="space-y-1.5">
        <span class="text-xs font-medium text-muted-foreground">{{ t('accent') }}</span>
        <div class="flex flex-wrap gap-1.5">
          <button
            v-for="(acc, index) in currentTheme.accents"
            :key="index"
            type="button"
            :aria-label="String(acc)"
            :class="
              cn(
                'size-5 rounded-full transition-transform cursor-pointer ring-offset-2 ring-offset-popover',
                themeState.accentIndex === index
                  ? 'scale-110 ring-2 ring-foreground'
                  : 'hover:scale-110',
              )
            "
            :style="{ background: accentHex(currentTheme, acc) }"
            @click="selectAccent(index)"
          />
        </div>
      </div>
    </PopoverContent>
  </Popover>
</template>
