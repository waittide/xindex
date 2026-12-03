<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import {
  ChevronDown,
  Globe,
  Languages,
  Loader2,
  Monitor,
  Moon,
  Palette,
  Plus,
  RefreshCw,
  Search,
  Sparkles,
  Sun,
  Trash2,
} from '@lucide/vue'
import { flavors } from '@catppuccin/palette'
import { toast } from 'vue-sonner'
import { cn } from '@/lib/utils'
import { currentLanguageRef, LANGUAGES, setLanguage, t, type LanguageCode } from '@/i18n'
import {
  isMetadataProviderEnabled,
  isProviderEnabled,
  loadProviders,
  METADATA_CATEGORY_IDS,
  providerValues,
  searchMetadata,
  setProviderValues,
  setTranslationProvider,
  toggleMetadataProvider,
  translateText,
  type MetadataCandidate,
  type MetadataCategoryId,
  type RegisteredProvider,
} from '@/settings'
import {
  ACCENT_NAMES,
  allThemes,
  applyTheme,
  createCustomTheme,
  loadCustomThemes,
  loadThemeState,
  NEUTRAL_COLORS,
  saveCustomThemes,
  saveThemeState,
  type AccentName,
  type DisplayMode,
  type Flavor,
  type Theme,
  type ThemeColors,
} from '@/themes'
import { Badge } from './ui/badge'
import { Button } from './ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from './ui/card'
import { Input } from './ui/input'
import { Label } from './ui/label'
import { ScrollArea } from './ui/scroll-area'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from './ui/select'
import { Separator } from './ui/separator'
import { Switch } from './ui/switch'
import { Tabs, TabsContent, TabsList, TabsTrigger } from './ui/tabs'

const activeTab = ref('translation')
const providers = ref<RegisteredProvider[]>([])
const providersLoading = ref(false)
const providersError = ref('')
const settingsVersion = ref(0)

const expandedTranslation = ref<string | null>(null)
const expandedMetadata = ref<string | null>(null)

const testSourceText = ref('Hello world')
const testTargetLang = ref('zh-Hans')
const testTranslateResult = ref('')
const testingTranslateId = ref('')

const metadataKeyword = ref('')
const testingMetaKey = ref('')
const metadataResults = ref<MetadataCandidate[]>([])

const providerDrafts = reactive<Record<string, Record<string, string>>>({})

function syncDrafts() {
  for (const p of providers.value) {
    providerDrafts[p.id] = { ...providerValues(p.id) }
  }
}

async function fetchRegistry(force = false) {
  providersLoading.value = true
  providersError.value = ''
  try {
    providers.value = await loadProviders(force)
    syncDrafts()
  } catch (err) {
    providersError.value = err instanceof Error ? err.message : String(err)
  } finally {
    providersLoading.value = false
  }
}

const translationProviders = computed(() => {
  void settingsVersion.value
  return providers.value.filter((p) => p.kind === 'translate')
})

const metadataCategories = computed(() => {
  void settingsVersion.value
  const labelMap: Record<MetadataCategoryId, string> = {
    novels: t('novels'),
    movies: t('movies'),
    shows: t('shows'),
  }
  return METADATA_CATEGORY_IDS.map((id) => ({
    id,
    label: labelMap[id],
    providers: providers.value.filter(
      (p) => p.kind === 'metadata' && (p.categories ?? []).includes(id),
    ),
  }))
})

function updateField(providerId: string, key: string, value: string) {
  if (!providerDrafts[providerId]) providerDrafts[providerId] = {}
  providerDrafts[providerId][key] = value
  setProviderValues(providerId, { [key]: value })
  settingsVersion.value += 1
}

function toggleTranslate(id: string, enabled: boolean) {
  setTranslationProvider(enabled ? id : '')
  settingsVersion.value += 1
}

function toggleMeta(id: string, category: MetadataCategoryId, enabled: boolean) {
  toggleMetadataProvider(id, category, enabled)
  settingsVersion.value += 1
}

async function testTranslate(id: string) {
  testingTranslateId.value = id
  testTranslateResult.value = ''
  try {
    const out = await translateText(
      testSourceText.value.trim() || 'Hello world',
      testTargetLang.value,
      id,
    )
    testTranslateResult.value = out
    toast.success(out)
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err))
  } finally {
    testingTranslateId.value = ''
  }
}

async function testMetadata(category: MetadataCategoryId, provider: RegisteredProvider) {
  const kw = metadataKeyword.value.trim()
  if (!kw) return
  testingMetaKey.value = `${category}:${provider.id}`
  metadataResults.value = []
  try {
    metadataResults.value = await searchMetadata(provider.id, kw, provider)
    if (metadataResults.value.length === 0) toast.info(t('settingsNoResult'))
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err))
  } finally {
    testingMetaKey.value = ''
  }
}

// 主题管理
const themeState = ref(loadThemeState())
const customThemes = ref<Theme[]>(loadCustomThemes())
const themes = computed(() => allThemes(customThemes.value))
const lightThemes = computed(() => themes.value.filter((th) => th.mode === 'light'))
const darkThemes = computed(() => themes.value.filter((th) => th.mode === 'dark'))

function commitThemeState(partial: Partial<typeof themeState.value>) {
  themeState.value = { ...themeState.value, ...partial }
  saveThemeState(themeState.value)
  applyTheme()
}

function selectTheme(id: string) {
  const th = themes.value.find((item) => item.id === id)
  const accentIndex =
    th && th.accents[themeState.value.accentIndex] ? themeState.value.accentIndex : 0
  commitThemeState({ selectedThemeId: id, accentIndex })
}

function selectThemeAccent(id: string, index: number) {
  commitThemeState({ selectedThemeId: id, accentIndex: index })
}

function setDisplayMode(mode: DisplayMode) {
  commitThemeState({ displayMode: mode })
}

function themeAccentHex(theme: Theme, accent: AccentName | string): string {
  if (ACCENT_NAMES.includes(accent as AccentName)) {
    return flavors[theme.flavor].colors[accent as AccentName].hex
  }
  return accent
}

function deleteCustomTheme(id: string) {
  customThemes.value = customThemes.value.filter((th) => th.id !== id)
  saveCustomThemes(customThemes.value)
  if (themeState.value.selectedThemeId === id) {
    commitThemeState({ selectedThemeId: 'mocha', accentIndex: 3 })
  }
}

// 自定义主题创建（零原生 <input type="color">，采用 Catppuccin 预设色板 + Hex 输入）
const customOpen = ref(false)
const customName = ref('')
const customMode = ref<'light' | 'dark'>('dark')
const customFlavor = ref<Flavor>('mocha')
const customAccentHex = ref('#cba6f7')
const customAccents = ref<string[]>(['#cba6f7', '#89b4fa', '#a6e3a1'])
const customColors = reactive<ThemeColors>({})

const presetSwatches = [
  '#f5e0dc',
  '#f2cdcd',
  '#f5c2e7',
  '#cba6f7',
  '#f38ba8',
  '#eba0ac',
  '#fab387',
  '#f9e2af',
  '#a6e3a1',
  '#94e2d5',
  '#89dceb',
  '#74c7ec',
  '#89b4fa',
  '#b4befe',
]

function addCustomAccent() {
  const hex = customAccentHex.value.trim()
  if (/^#[0-9a-fA-F]{6}$/.test(hex) && !customAccents.value.includes(hex)) {
    customAccents.value.push(hex)
  }
}

function saveNewCustomTheme() {
  if (customAccents.value.length === 0) {
    toast.error('请至少添加一个有效的十六进制强调色（如 #cba6f7）')
    return
  }
  const flavor: Flavor =
    customMode.value === 'light'
      ? 'latte'
      : customFlavor.value === 'latte'
        ? 'mocha'
        : customFlavor.value
  const created = createCustomTheme(
    customName.value || t('customThemeDefault'),
    customMode.value,
    flavor,
    customAccents.value,
    { ...customColors },
  )
  customThemes.value = [...customThemes.value, created]
  saveCustomThemes(customThemes.value)
  commitThemeState({ selectedThemeId: created.id, accentIndex: 0 })
  customName.value = ''
  customOpen.value = false
  toast.success(`已创建主题：${created.name}`)
}

function onLanguageChange(code: string) {
  setLanguage(code as LanguageCode)
}

onMounted(() => {
  void fetchRegistry(false)
})
</script>

<template>
  <ScrollArea class="min-h-0 flex-1">
    <div class="mx-auto max-w-4xl space-y-6 px-4 py-6">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 class="text-xl font-semibold tracking-tight">{{ t('settings') }}</h1>
          <p class="text-xs text-muted-foreground mt-0.5">{{ t('settingsProviderHint') }}</p>
        </div>
        <Button
          variant="outline"
          size="sm"
          :disabled="providersLoading"
          @click="fetchRegistry(true)"
        >
          <RefreshCw class="size-3.5" :class="providersLoading && 'animate-spin'" />
          <span>{{ t('refresh') }}</span>
        </Button>
      </div>

      <Tabs v-model="activeTab" class="space-y-4">
        <TabsList>
          <TabsTrigger value="translation">
            <Languages class="size-3.5" />
            <span>{{ t('settingsTabsTranslation') }}</span>
          </TabsTrigger>
          <TabsTrigger value="metadata">
            <Search class="size-3.5" />
            <span>{{ t('settingsTabsMetadata') }}</span>
          </TabsTrigger>
          <TabsTrigger value="theme">
            <Palette class="size-3.5" />
            <span>{{ t('settingsTabsTheme') }}</span>
          </TabsTrigger>
          <TabsTrigger value="language">
            <Globe class="size-3.5" />
            <span>{{ t('language') }}</span>
          </TabsTrigger>
        </TabsList>

        <!-- 翻译服务 -->
        <TabsContent value="translation" class="space-y-3">
          <p class="text-xs text-muted-foreground">{{ t('translationSingle') }}</p>

          <div
            v-if="providersLoading"
            class="flex items-center gap-2 py-8 text-xs text-muted-foreground"
          >
            <Loader2 class="size-4 animate-spin text-primary" />
            <span>{{ t('settingsProvidersLoading') }}</span>
          </div>
          <div
            v-else-if="providersError"
            class="rounded-lg border border-destructive/40 bg-destructive/10 p-4 text-xs text-destructive"
          >
            {{ t('settingsProvidersFailed', { message: providersError }) }}
          </div>
          <div
            v-else-if="translationProviders.length === 0"
            class="rounded-lg border border-dashed border-border p-8 text-center text-xs text-muted-foreground"
          >
            {{ t('settingsNoProviders') }}
          </div>

          <Card v-for="provider in translationProviders" :key="provider.id">
            <CardHeader class="flex flex-row items-center justify-between gap-3 space-y-0 py-3.5">
              <button
                type="button"
                class="flex flex-1 items-center gap-2 text-left cursor-pointer"
                @click="
                  expandedTranslation = expandedTranslation === provider.id ? null : provider.id
                "
              >
                <ChevronDown
                  class="size-4 text-muted-foreground transition-transform"
                  :class="expandedTranslation === provider.id && 'rotate-180'"
                />
                <span class="font-medium text-sm">{{ provider.name }}</span>
                <Badge variant="outline" class="font-mono text-[10px]">{{ provider.id }}</Badge>
                <Badge v-if="provider.source" variant="secondary" class="text-[10px]">{{
                  provider.source
                }}</Badge>
              </button>
              <Switch
                :model-value="isProviderEnabled(provider.id)"
                @update:model-value="(val) => toggleTranslate(provider.id, val)"
              />
            </CardHeader>
            <CardContent
              v-if="expandedTranslation === provider.id"
              class="space-y-3 border-t border-border pt-3.5"
            >
              <p v-if="!provider.config?.length" class="text-xs text-muted-foreground">
                {{ t('settingsNoConfig') }}
              </p>
              <div v-else class="grid gap-3 sm:grid-cols-2">
                <div v-for="field in provider.config" :key="field.key" class="space-y-1">
                  <Label class="text-xs">
                    {{ field.label || field.key }}
                    <span v-if="field.required" class="text-destructive">*</span>
                  </Label>
                  <Input
                    :type="field.type === 'password' ? 'password' : 'text'"
                    :model-value="providerDrafts[provider.id]?.[field.key] ?? ''"
                    :placeholder="field.default || field.key"
                    class="h-8 text-xs"
                    @update:model-value="(val) => updateField(provider.id, field.key, val)"
                  />
                </div>
              </div>
              <Separator />
              <div class="flex flex-wrap items-center gap-2">
                <Input
                  v-model="testSourceText"
                  class="h-8 flex-1 min-w-40 text-xs"
                  placeholder="测试文本"
                />
                <Input
                  v-model="testTargetLang"
                  class="h-8 w-24 text-xs font-mono"
                  placeholder="zh-Hans"
                />
                <Button
                  size="sm"
                  variant="secondary"
                  :disabled="testingTranslateId === provider.id"
                  @click="testTranslate(provider.id)"
                >
                  <Loader2
                    v-if="testingTranslateId === provider.id"
                    class="size-3.5 animate-spin"
                  />
                  <span>{{ t('test') }}</span>
                </Button>
              </div>
              <p
                v-if="testTranslateResult"
                class="rounded-md bg-secondary/70 px-3 py-2 text-xs text-foreground"
              >
                {{ testTranslateResult }}
              </p>
            </CardContent>
          </Card>
        </TabsContent>

        <!-- 元数据服务 -->
        <TabsContent value="metadata" class="space-y-5">
          <div
            v-if="providersLoading"
            class="flex items-center gap-2 py-8 text-xs text-muted-foreground"
          >
            <Loader2 class="size-4 animate-spin text-primary" />
            <span>{{ t('settingsProvidersLoading') }}</span>
          </div>
          <div
            v-else-if="providersError"
            class="rounded-lg border border-destructive/40 bg-destructive/10 p-4 text-xs text-destructive"
          >
            {{ t('settingsProvidersFailed', { message: providersError }) }}
          </div>
          <template v-else>
            <div v-for="cat in metadataCategories" :key="cat.id" class="space-y-2.5">
              <h3 class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                {{ cat.label }}
              </h3>
              <p v-if="cat.providers.length === 0" class="text-xs text-muted-foreground">
                {{ t('settingsNoProviders') }}
              </p>
              <Card v-for="provider in cat.providers" :key="`${cat.id}:${provider.id}`">
                <CardHeader class="flex flex-row items-center justify-between gap-3 space-y-0 py-3">
                  <button
                    type="button"
                    class="flex flex-1 items-center gap-2 text-left cursor-pointer"
                    @click="
                      expandedMetadata =
                        expandedMetadata === `${cat.id}:${provider.id}`
                          ? null
                          : `${cat.id}:${provider.id}`
                    "
                  >
                    <ChevronDown
                      class="size-4 text-muted-foreground transition-transform"
                      :class="expandedMetadata === `${cat.id}:${provider.id}` && 'rotate-180'"
                    />
                    <span class="font-medium text-sm">{{ provider.name }}</span>
                    <Badge variant="outline" class="font-mono text-[10px]">{{ provider.id }}</Badge>
                  </button>
                  <Switch
                    :model-value="isMetadataProviderEnabled(provider.id, cat.id)"
                    @update:model-value="(val) => toggleMeta(provider.id, cat.id, val)"
                  />
                </CardHeader>
                <CardContent
                  v-if="expandedMetadata === `${cat.id}:${provider.id}`"
                  class="space-y-3 border-t border-border pt-3"
                >
                  <p v-if="!provider.config?.length" class="text-xs text-muted-foreground">
                    {{ t('settingsNoConfig') }}
                  </p>
                  <div v-else class="grid gap-3 sm:grid-cols-2">
                    <div v-for="field in provider.config" :key="field.key" class="space-y-1">
                      <Label class="text-xs">{{ field.label || field.key }}</Label>
                      <Input
                        :type="field.type === 'password' ? 'password' : 'text'"
                        :model-value="providerDrafts[provider.id]?.[field.key] ?? ''"
                        :placeholder="field.default || field.key"
                        class="h-8 text-xs"
                        @update:model-value="(val) => updateField(provider.id, field.key, val)"
                      />
                    </div>
                  </div>
                  <Separator />
                  <div class="flex gap-2">
                    <Input
                      v-model="metadataKeyword"
                      :placeholder="t('settingsKeyword')"
                      class="h-8 text-xs"
                      @keydown.enter.prevent="testMetadata(cat.id, provider)"
                    />
                    <Button
                      size="sm"
                      variant="secondary"
                      :disabled="testingMetaKey === `${cat.id}:${provider.id}`"
                      @click="testMetadata(cat.id, provider)"
                    >
                      <Loader2
                        v-if="testingMetaKey === `${cat.id}:${provider.id}`"
                        class="size-3.5 animate-spin"
                      />
                      <span>{{ t('test') }}</span>
                    </Button>
                  </div>
                  <div v-if="metadataResults.length" class="grid gap-2 sm:grid-cols-2">
                    <div
                      v-for="item in metadataResults"
                      :key="item.source_id"
                      class="flex items-center gap-2 rounded-lg border border-border bg-background p-2 text-xs"
                    >
                      <img
                        v-if="item.image"
                        :src="item.image"
                        alt=""
                        class="size-10 rounded object-cover"
                      />
                      <div class="min-w-0">
                        <div class="truncate font-medium">{{ item.title_cn || item.title }}</div>
                        <div class="text-[11px] text-muted-foreground">{{ item.date ?? '' }}</div>
                      </div>
                    </div>
                  </div>
                </CardContent>
              </Card>
            </div>
          </template>
        </TabsContent>

        <!-- 主题与外观 -->
        <TabsContent value="theme" class="space-y-5">
          <Card>
            <CardHeader>
              <CardTitle class="text-sm">{{ t('themeMode') }}</CardTitle>
              <CardDescription class="text-xs">{{ t('settingsThemeHint') }}</CardDescription>
            </CardHeader>
            <CardContent class="space-y-4">
              <div class="inline-flex rounded-lg bg-secondary p-1">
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
                      'inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors cursor-pointer',
                      themeState.displayMode === item.id
                        ? 'bg-background text-foreground shadow-xs'
                        : 'text-muted-foreground hover:text-foreground',
                    )
                  "
                  @click="setDisplayMode(item.id)"
                >
                  <component :is="item.icon" class="size-3.5" />
                  <span>{{ item.label }}</span>
                </button>
              </div>

              <div
                v-for="group in [
                  { label: t('displayLight'), list: lightThemes },
                  { label: t('displayDark'), list: darkThemes },
                ]"
                :key="group.label"
                class="space-y-2"
              >
                <h4 class="text-xs font-semibold text-muted-foreground">{{ group.label }}</h4>
                <div class="grid gap-3 sm:grid-cols-2">
                  <div
                    v-for="th in group.list"
                    :key="th.id"
                    :class="
                      cn(
                        'rounded-xl border p-3 transition-colors cursor-pointer space-y-2.5',
                        themeState.selectedThemeId === th.id
                          ? 'border-primary bg-primary/10'
                          : 'border-border bg-background/60 hover:border-primary/40',
                      )
                    "
                    @click="selectTheme(th.id)"
                  >
                    <div class="flex items-center justify-between gap-2">
                      <div class="flex items-center gap-2">
                        <strong class="text-sm">{{ th.name }}</strong>
                        <Badge variant="secondary" class="text-[10px]">
                          {{ th.mode === 'light' ? t('displayLight') : t('displayDark') }}
                        </Badge>
                      </div>
                      <Button
                        v-if="th.custom"
                        variant="ghost"
                        size="icon-xs"
                        class="text-destructive"
                        @click.stop="deleteCustomTheme(th.id)"
                      >
                        <Trash2 class="size-3.5" />
                      </Button>
                    </div>
                    <div class="flex flex-wrap gap-1.5">
                      <button
                        v-for="(accent, index) in th.accents"
                        :key="index"
                        type="button"
                        :class="
                          cn(
                            'size-5 rounded-full transition-transform cursor-pointer ring-offset-2 ring-offset-card',
                            themeState.selectedThemeId === th.id && themeState.accentIndex === index
                              ? 'scale-110 ring-2 ring-foreground'
                              : 'hover:scale-110',
                          )
                        "
                        :style="{ background: themeAccentHex(th, accent) }"
                        @click.stop="selectThemeAccent(th.id, index)"
                      />
                    </div>
                  </div>
                </div>
              </div>
            </CardContent>
          </Card>

          <!-- 新增自定义主题 -->
          <Card>
            <CardHeader class="flex flex-row items-center justify-between space-y-0">
              <div>
                <CardTitle class="text-sm flex items-center gap-1.5">
                  <Sparkles class="size-4 text-primary" />
                  <span>{{ t('customThemeDefault') }}</span>
                </CardTitle>
                <CardDescription class="text-xs">{{ t('themeColorsHint') }}</CardDescription>
              </div>
              <Button variant="outline" size="sm" @click="customOpen = !customOpen">
                <Plus class="size-3.5" />
                <span>{{ customOpen ? '收起' : '新建主题' }}</span>
              </Button>
            </CardHeader>
            <CardContent v-if="customOpen" class="space-y-4 border-t border-border pt-4">
              <div class="grid gap-3 sm:grid-cols-3">
                <div class="space-y-1">
                  <Label class="text-xs">主题名称</Label>
                  <Input
                    v-model="customName"
                    :placeholder="t('customThemeDefault')"
                    class="h-8 text-xs"
                  />
                </div>
                <div class="space-y-1">
                  <Label class="text-xs">{{ t('themeMode') }}</Label>
                  <Select v-model="customMode">
                    <SelectTrigger class="h-8 text-xs"><SelectValue /></SelectTrigger>
                    <SelectContent>
                      <SelectItem value="dark">{{ t('displayDark') }}</SelectItem>
                      <SelectItem value="light">{{ t('displayLight') }}</SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <div class="space-y-1">
                  <Label class="text-xs">{{ t('themeBase') }}</Label>
                  <Select v-model="customFlavor" :disabled="customMode === 'light'">
                    <SelectTrigger class="h-8 text-xs"><SelectValue /></SelectTrigger>
                    <SelectContent>
                      <SelectItem value="mocha">Mocha</SelectItem>
                      <SelectItem value="macchiato">Macchiato</SelectItem>
                      <SelectItem value="frappe">Frappé</SelectItem>
                      <SelectItem value="latte">Latte</SelectItem>
                    </SelectContent>
                  </Select>
                </div>
              </div>

              <div class="space-y-2">
                <Label class="text-xs">{{ t('themeAccentList') }}</Label>
                <div class="flex flex-wrap gap-1.5">
                  <button
                    v-for="swatch in presetSwatches"
                    :key="swatch"
                    type="button"
                    class="size-5 rounded-full border border-border cursor-pointer hover:scale-110 transition-transform"
                    :style="{ background: swatch }"
                    @click="customAccentHex = swatch"
                  />
                </div>
                <div class="flex gap-2">
                  <Input
                    v-model="customAccentHex"
                    placeholder="#cba6f7"
                    class="h-8 w-36 font-mono text-xs"
                  />
                  <Button variant="outline" size="sm" @click="addCustomAccent">
                    <Plus class="size-3.5" /> 添加
                  </Button>
                </div>
                <div class="flex flex-wrap gap-1.5">
                  <Badge
                    v-for="(hex, idx) in customAccents"
                    :key="hex"
                    variant="secondary"
                    class="gap-1.5 pr-1 font-mono"
                  >
                    <span class="size-3 rounded-full" :style="{ background: hex }" />
                    <span>{{ hex }}</span>
                    <button
                      type="button"
                      class="px-0.5 cursor-pointer"
                      @click="customAccents.splice(idx, 1)"
                    >
                      ×
                    </button>
                  </Badge>
                </div>
              </div>

              <div class="space-y-2">
                <Label class="text-xs">{{ t('themeColors') }}</Label>
                <div class="grid gap-2 sm:grid-cols-3">
                  <div v-for="key in NEUTRAL_COLORS" :key="key" class="flex items-center gap-1.5">
                    <span class="w-20 truncate font-mono text-[11px] text-muted-foreground">{{
                      key
                    }}</span>
                    <Input
                      :model-value="customColors[key] ?? ''"
                      placeholder="#hex"
                      class="h-7 font-mono text-[11px]"
                      @update:model-value="(v) => (customColors[key] = v)"
                    />
                  </div>
                </div>
              </div>

              <div class="flex justify-end">
                <Button size="sm" @click="saveNewCustomTheme">保存自定义主题</Button>
              </div>
            </CardContent>
          </Card>
        </TabsContent>

        <!-- 语言设置 -->
        <TabsContent value="language">
          <Card>
            <CardHeader>
              <CardTitle class="text-sm">{{ t('language') }}</CardTitle>
            </CardHeader>
            <CardContent class="grid gap-2 sm:grid-cols-3">
              <button
                v-for="lang in LANGUAGES"
                :key="lang.value"
                type="button"
                :class="
                  cn(
                    'flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm transition-colors cursor-pointer',
                    currentLanguageRef === lang.value
                      ? 'border-primary bg-primary/15 font-medium text-foreground'
                      : 'border-border bg-background hover:bg-accent',
                  )
                "
                @click="onLanguageChange(lang.value)"
              >
                <span>{{ lang.label }}</span>
                <span class="font-mono text-xs text-muted-foreground">{{ lang.value }}</span>
              </button>
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>
    </div>
  </ScrollArea>
</template>
