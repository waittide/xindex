<script setup lang="ts">
import { ref, watch } from 'vue'
import { Loader2, Pencil, Plus, Trash2 } from '@lucide/vue'
import { toast } from 'vue-sonner'
import { RESOURCE_APIS } from '@/api'
import { ct } from '@/calendarI18n'
import { localizeTitle, t } from '@/i18n'
import type { CalendarItem, Episode, ItemSummary } from '@/types'
import { Badge } from '../ui/badge'
import { Button } from '../ui/button'
import { ScrollArea } from '../ui/scroll-area'
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '../ui/sheet'

const props = defineProps<{
  open: boolean
  show: CalendarItem | null
  refreshKey: number
}>()

const emit = defineEmits<{
  'update:open': [value: boolean]
  addEpisode: [showId: number]
  editEpisode: [episode: Episode]
  deleteEpisode: [episode: ItemSummary]
}>()

const loading = ref(false)
const episodes = ref<ItemSummary[]>([])
const total = ref(0)

async function load() {
  if (!props.show) return
  loading.value = true
  try {
    const page = await RESOURCE_APIS.episode.list({ showId: props.show.id, pageSize: 200 })
    episodes.value = page.items
    total.value = page.total
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err))
  } finally {
    loading.value = false
  }
}

watch(
  () => [props.open, props.show?.id, props.refreshKey],
  ([isOpen]) => {
    if (isOpen && props.show) void load()
  },
  { immediate: true },
)

async function openEdit(summary: ItemSummary) {
  try {
    const full = (await RESOURCE_APIS.episode.get(summary.id)) as Episode
    emit('editEpisode', full)
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err))
  }
}
</script>

<template>
  <Sheet :open="open" @update:open="(v) => emit('update:open', v)">
    <SheetContent side="right" class="p-0 sm:max-w-lg">
      <SheetHeader>
        <SheetTitle>{{ show ? localizeTitle(show.title) : ct('manageEpisodes') }}</SheetTitle>
        <SheetDescription>
          {{ t('episodesCount', { count: total }) }}
        </SheetDescription>
      </SheetHeader>

      <div class="flex items-center justify-between border-b border-border px-5 py-2.5">
        <span class="text-xs text-muted-foreground">Show #{{ show?.id }}</span>
        <Button v-if="show" size="xs" @click="emit('addEpisode', show.id)">
          <Plus class="size-3.5" />
          <span>{{ t('addEpisode') }}</span>
        </Button>
      </div>

      <ScrollArea class="flex-1 min-h-0">
        <div class="space-y-1.5 p-4">
          <div
            v-if="loading"
            class="flex items-center justify-center py-12 text-xs text-muted-foreground gap-2"
          >
            <Loader2 class="size-4 animate-spin text-primary" />
            <span>{{ t('loadingEpisodes') }}</span>
          </div>
          <div
            v-else-if="episodes.length === 0"
            class="py-12 text-center text-xs text-muted-foreground"
          >
            {{ t('noEpisodes') }}
          </div>
          <div
            v-for="ep in episodes"
            :key="ep.id"
            class="flex items-center justify-between gap-2 rounded-lg border border-border bg-background/70 px-3 py-2 text-xs"
          >
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5">
                <Badge variant="secondary" class="px-1.5 py-0 text-[10px] font-mono tabular-nums">
                  EP {{ ep.ep ?? ep.sort ?? ep.id }}
                </Badge>
                <span class="truncate font-medium text-foreground">{{
                  localizeTitle(ep.title)
                }}</span>
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-1">
              <Button variant="ghost" size="icon-xs" :aria-label="t('edit')" @click="openEdit(ep)">
                <Pencil class="size-3.5" />
              </Button>
              <Button
                variant="ghost"
                size="icon-xs"
                class="text-destructive hover:bg-destructive/15 hover:text-destructive"
                :aria-label="t('delete')"
                @click="emit('deleteEpisode', ep)"
              >
                <Trash2 class="size-3.5" />
              </Button>
            </div>
          </div>
        </div>
      </ScrollArea>
    </SheetContent>
  </Sheet>
</template>
