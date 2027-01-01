<template>
  <UCard>
    <template #header>
      <div class="flex items-center justify-between gap-2">
        <h2 class="text-sm font-semibold text-default">原文</h2>
        <UBadge color="neutral" variant="outline" size="sm">{{ sourceLocale }}</UBadge>
      </div>
    </template>
    <div class="pt-code text-sm text-default">{{ sourceText }}</div>
  </UCard>
</template>

<script setup lang="ts">
defineProps<{
  sourceLocale: string
  sourceText: string
}>()
</script>
