<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { CalendarDays, Library, Settings } from '@lucide/vue'
import { Toaster, toast } from 'vue-sonner'
import { cn } from '@/lib/utils'
import { RESOURCE_APIS } from '@/api'
import { IS_STATIC_MODE } from '@/calendarData'
import { ct } from '@/calendarI18n'
import { localizeTitle, resourceLabelKey, t } from '@/i18n'
import { initThemeSystem } from '@/themes'
import type {
  CalendarItem,
  CalendarKind,
  Episode,
  ItemSummary,
  LibraryModel,
  ResourceName,
} from '@/types'
import { RESOURCES } from '@/types'
import AppearancePopover from '@/components/AppearancePopover.vue'
import CalendarView from '@/components/calendar/CalendarView.vue'

const EpisodesSheet = defineAsyncComponent(() => import('@/components/calendar/EpisodesSheet.vue'))
const ItemForm = defineAsyncComponent(() => import('@/components/ItemForm.vue'))
const LibraryView = defineAsyncComponent(() => import('@/components/LibraryView.vue'))
const SettingsView = defineAsyncComponent(() => import('@/components/SettingsView.vue'))
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Badge } from '@/components/ui/badge'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { TooltipProvider } from '@/components/ui/tooltip'

const route = useRoute()
const router = useRouter()

const activeSurface = computed<'calendar' | 'library' | 'settings'>(() => {
  if (IS_STATIC_MODE) return 'calendar'
  if (route.path === '/settings') return 'settings'
  if (route.path === '/' || route.path === '/calendar') return 'calendar'
  return 'library'
})

// 共享资源编辑器状态（日历视图与资料库视图共用）
const editorOpen = ref(false)
const editorResource = ref<ResourceName>('show')
const editorInitial = ref<LibraryModel>()
const editorMembers = ref<ItemSummary[]>([])
const editorDefaultShowId = ref<number>()
const editorDefaultDate = ref<string>()
const mutating = ref(false)
const refreshVersion = ref(0)

// 共享删除确认 AlertDialog（彻底替代 window.confirm）
const confirmOpen = ref(false)
const pendingDelete = ref<{ resource: ResourceName; id: number; title: string } | null>(null)

// 日历内单集管理 Sheet
const episodesSheetOpen = ref(false)
const episodesTargetShow = ref<CalendarItem | null>(null)
const episodesRefreshKey = ref(0)

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

async function openEditor(options: {
  resource: ResourceName
  initial?: LibraryModel
  defaultShowId?: number
  defaultDate?: string
}) {
  if (IS_STATIC_MODE) return
  editorResource.value = options.resource
  editorInitial.value = options.initial
  editorDefaultShowId.value = options.defaultShowId
  editorDefaultDate.value = options.defaultDate
  editorMembers.value = []

  const memberResource = RESOURCES[options.resource].memberResource
  const needShows = options.resource === 'episode' && !options.defaultShowId
  const fetchKind = memberResource ?? (needShows ? 'show' : undefined)
  if (fetchKind) {
    try {
      editorMembers.value = (await RESOURCE_APIS[fetchKind].list({ pageSize: 100 })).items
    } catch (err) {
      toast.error(`无法读取关联条目：${errorMessage(err)}`)
    }
  }
  editorOpen.value = true
}

function handleCreateForDate(kind: CalendarKind, date: string) {
  void openEditor({ resource: kind, defaultDate: date })
}

async function handleCalendarEdit(item: CalendarItem) {
  try {
    const full = await RESOURCE_APIS[item.kind].get(item.id)
    await openEditor({ resource: item.kind, initial: full })
  } catch (err) {
    toast.error(errorMessage(err))
  }
}

function handleCalendarDelete(item: CalendarItem) {
  pendingDelete.value = {
    resource: item.kind,
    id: item.id,
    title: localizeTitle(item.title),
  }
  confirmOpen.value = true
}

function handleOpenInLibrary(item: CalendarItem) {
  void router.push(`/${item.kind}/${item.id}`)
}

function handleManageEpisodes(item: CalendarItem) {
  episodesTargetShow.value = item
  episodesSheetOpen.value = true
}

function handleLibraryCreate(resource: ResourceName, defaultShowId?: number) {
  void openEditor({ resource, defaultShowId })
}

function handleLibraryEdit(resource: ResourceName, item: LibraryModel) {
  void openEditor({ resource, initial: item })
}

function handleRequestDelete(resource: ResourceName, id: number, title: string) {
  pendingDelete.value = { resource, id, title }
  confirmOpen.value = true
}

async function handleSave(payload: unknown) {
  mutating.value = true
  const savedResource = editorResource.value
  try {
    const api = RESOURCE_APIS[savedResource]
    const result = editorInitial.value
      ? await api.update(editorInitial.value.id, payload)
      : await api.create(payload)
    editorOpen.value = false
    editorInitial.value = undefined
    editorDefaultShowId.value = undefined
    editorDefaultDate.value = undefined
    refreshVersion.value += 1
    if (savedResource === 'episode') {
      episodesRefreshKey.value += 1
    }
    if (activeSurface.value === 'library' && savedResource === route.params.resource) {
      void router.push(`/${savedResource}/${result.id}`)
    }
    toast.success(t('saved', { name: t(resourceLabelKey(savedResource)) }))
  } catch (err) {
    toast.error(t('saveFailed', { message: errorMessage(err) }))
  } finally {
    mutating.value = false
  }
}

async function confirmDelete() {
  const target = pendingDelete.value
  if (!target) return
  confirmOpen.value = false
  mutating.value = true
  try {
    await RESOURCE_APIS[target.resource].delete(target.id)
    refreshVersion.value += 1
    if (target.resource === 'episode') {
      episodesRefreshKey.value += 1
    } else if (
      activeSurface.value === 'library' &&
      route.params.resource === target.resource &&
      Number(route.params.id) === target.id
    ) {
      void router.push(`/${target.resource}`)
    }
    toast.success(target.resource === 'episode' ? t('episodeDeleted') : t('itemDeleted'))
  } catch (err) {
    toast.error(t('deleteFailed', { message: errorMessage(err) }))
  } finally {
    mutating.value = false
    pendingDelete.value = null
  }
}

let disposeTheme: (() => void) | null = null
onMounted(() => {
  disposeTheme = initThemeSystem()
})
onBeforeUnmount(() => {
  disposeTheme?.()
})
</script>

<template>
  <TooltipProvider>
    <div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
      <!-- 顶栏导航 -->
      <header
        class="flex h-13 shrink-0 items-center justify-between gap-3 border-b border-border bg-card px-4"
      >
        <div class="flex items-center gap-3 min-w-0">
          <button
            type="button"
            class="flex items-center gap-2 cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-md"
            @click="router.push('/')"
          >
            <span
              class="flex size-7 items-center justify-center rounded-lg bg-primary text-xs font-bold text-primary-foreground shadow-xs"
            >
              源
            </span>
            <span class="text-sm font-semibold tracking-tight">XIndex</span>
          </button>

          <Badge v-if="IS_STATIC_MODE" variant="secondary" class="text-[10px]">
            {{ ct('staticBadge') }}
          </Badge>

          <!-- 视图切换（服务端模式支持在 日历 / 资料库 / 设置 间切换，默认日历） -->
          <nav
            v-if="!IS_STATIC_MODE"
            class="ml-1 inline-flex items-center rounded-lg bg-secondary p-0.5 text-xs"
          >
            <button
              type="button"
              :class="
                cn(
                  'inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-medium transition-colors cursor-pointer',
                  activeSurface === 'calendar'
                    ? 'bg-background text-foreground shadow-xs'
                    : 'text-muted-foreground hover:text-foreground',
                )
              "
              @click="router.push('/')"
            >
              <CalendarDays class="size-3.5" />
              <span>{{ ct('viewCalendar') }}</span>
            </button>
            <button
              type="button"
              :class="
                cn(
                  'inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-medium transition-colors cursor-pointer',
                  activeSurface === 'library'
                    ? 'bg-background text-foreground shadow-xs'
                    : 'text-muted-foreground hover:text-foreground',
                )
              "
              @click="router.push('/show')"
            >
              <Library class="size-3.5" />
              <span>{{ ct('viewLibrary') }}</span>
            </button>
            <button
              type="button"
              :class="
                cn(
                  'inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-medium transition-colors cursor-pointer',
                  activeSurface === 'settings'
                    ? 'bg-background text-foreground shadow-xs'
                    : 'text-muted-foreground hover:text-foreground',
                )
              "
              @click="router.push('/settings')"
            >
              <Settings class="size-3.5" />
              <span>{{ t('settings') }}</span>
            </button>
          </nav>
        </div>

        <div class="flex items-center gap-2">
          <AppearancePopover />
        </div>
      </header>

      <!-- 主内容区 -->
      <main class="flex min-h-0 flex-1 overflow-hidden">
        <CalendarView
          v-if="activeSurface === 'calendar'"
          :mutating="mutating"
          :refresh-version="refreshVersion"
          @create-for-date="handleCreateForDate"
          @edit-item="handleCalendarEdit"
          @delete-item="handleCalendarDelete"
          @open-in-library="handleOpenInLibrary"
          @manage-episodes="handleManageEpisodes"
        />

        <LibraryView
          v-else-if="activeSurface === 'library'"
          :mutating="mutating"
          :refresh-version="refreshVersion"
          @open-create="handleLibraryCreate"
          @open-edit="handleLibraryEdit"
          @request-delete="handleRequestDelete"
        />

        <SettingsView v-else />
      </main>

      <!-- 统一编辑弹窗（仅服务端模式） -->
      <Dialog v-if="!IS_STATIC_MODE" v-model:open="editorOpen">
        <DialogContent class="max-w-3xl p-5">
          <DialogHeader class="sr-only">
            <DialogTitle>{{ t(resourceLabelKey(editorResource)) }}</DialogTitle>
            <DialogDescription>{{ t('basicInfo') }}</DialogDescription>
          </DialogHeader>
          <ItemForm
            v-if="editorOpen"
            :resource="editorResource"
            :initial="editorInitial"
            :members="editorMembers"
            :busy="mutating"
            :default-show-id="editorDefaultShowId"
            :default-date="editorDefaultDate"
            @submit="handleSave"
            @cancel="editorOpen = false"
          />
        </DialogContent>
      </Dialog>

      <!-- 日历内的剧集单集管理抽屉 -->
      <EpisodesSheet
        v-if="!IS_STATIC_MODE"
        v-model:open="episodesSheetOpen"
        :show="episodesTargetShow"
        :refresh-key="episodesRefreshKey"
        @add-episode="(showId) => openEditor({ resource: 'episode', defaultShowId: showId })"
        @edit-episode="(ep: Episode) => openEditor({ resource: 'episode', initial: ep })"
        @delete-episode="
          (ep: ItemSummary) => handleRequestDelete('episode', ep.id, localizeTitle(ep.title))
        "
      />

      <!-- 统一删除确认弹窗（替代 window.confirm） -->
      <AlertDialog v-model:open="confirmOpen">
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{{ ct('confirmDeleteTitle') }}</AlertDialogTitle>
            <AlertDialogDescription v-if="pendingDelete">
              {{
                pendingDelete.resource === 'episode'
                  ? t('episodeDeleteConfirm', { name: pendingDelete.title, id: pendingDelete.id })
                  : t('itemDeleteConfirm', { name: pendingDelete.title, id: pendingDelete.id })
              }}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{{ ct('confirmCancel') }}</AlertDialogCancel>
            <AlertDialogAction @click="confirmDelete">{{ ct('confirmProceed') }}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <Toaster position="bottom-right" rich-colors />
    </div>
  </TooltipProvider>
</template>
