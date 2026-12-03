<script setup lang="ts">
import { PopoverRoot } from 'reka-ui'
defineProps<{ open?: boolean }>()
const emit = defineEmits<{ 'update:open': [value: boolean] }>()
</script>
<template>
  <PopoverRoot :open="open" @update:open="(v) => emit('update:open', v)">
    <slot />
  </PopoverRoot>
</template>
