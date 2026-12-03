<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { TabsRoot } from 'reka-ui'
import { cn } from '@/lib/utils'
const props = defineProps<{
  modelValue?: string
  defaultValue?: string
  class?: HTMLAttributes['class']
}>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
</script>
<template>
  <TabsRoot
    :model-value="modelValue"
    :default-value="defaultValue"
    :class="cn('flex flex-col gap-3', props.class)"
    @update:model-value="(v) => emit('update:modelValue', String(v))"
  >
    <slot />
  </TabsRoot>
</template>
