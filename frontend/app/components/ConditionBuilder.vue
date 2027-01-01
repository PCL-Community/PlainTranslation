<template>
  <div class="space-y-3">
    <div v-if="modelValue.length === 0" class="text-sm text-muted">
      还没有条件。添加至少一个条件，多个条件之间为“并且”关系。
    </div>
    <div
      v-for="(condition, index) in modelValue"
      :key="`${condition.type}-${index}`"
      class="rounded-lg border border-default p-3 space-y-2"
    >
      <div class="flex items-center justify-between gap-2">
        <span class="text-sm font-medium text-default">{{ conditionTypeLabel(condition.type) }}</span>
        <UButton
          icon="i-lucide-trash-2"
          color="error"
          variant="ghost"
          size="xs"
          aria-label="删除条件"
          @click="remove(index)"
        />
      </div>
      <template v-if="condition.type === 'account_age_days'">
        <UInput
          type="number"
          :model-value="condition.minDays ?? 0"
          placeholder="例如 180"
          @update:model-value="update(index, { minDays: Number($event) || 0 })"
        >
          <template #trailing>
            <span class="text-xs text-muted">天</span>
          </template>
        </UInput>
      </template>
      <template v-else-if="condition.type === 'email_domain'">
        <UInput
          :model-value="condition.domain ?? ''"
          placeholder="example.com"
          @update:model-value="update(index, { domain: String($event) })"
        />
        <UFormField label="匹配方式">
          <USelect
            :model-value="condition.includeSubdomains ? 'subdomains' : 'exact'"
            :items="domainModeOptions"
            value-key="value"
            @update:model-value="update(index, { includeSubdomains: $event === 'subdomains' })"
          />
        </UFormField>
      </template>
      <template v-else-if="condition.type === 'github_org'">
        <UInput
          type="number"
          :model-value="condition.orgId ?? 0"
          placeholder="GitHub 组织数字 ID"
          @update:model-value="update(index, { orgId: Number($event) || 0 })"
        />
      </template>
      <template v-else-if="condition.type === 'github_team'">
        <UInput
          type="number"
          :model-value="condition.teamId ?? 0"
          placeholder="GitHub 团队数字 ID"
          @update:model-value="update(index, { teamId: Number($event) || 0 })"
        />
      </template>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <USelect v-model="newType" :items="typeOptions" value-key="value" class="min-w-44" />
      <UButton icon="i-lucide-plus" label="添加条件" color="neutral" variant="subtle" @click="add" />
    </div>
  </div>
</template>

<script setup lang="ts">
import type { RuleCondition } from '~/types/api'
import {
  conditionTypeLabel,
  emptyCondition
} from '~/utils/conditions'

const props = defineProps<{
  modelValue: RuleCondition[]
}>()

const emit = defineEmits<{
  'update:modelValue': [value: RuleCondition[]]
}>()

const newType = ref<RuleCondition['type']>('account_age_days')

const typeOptions = [
  { label: '账号注册天数', value: 'account_age_days' },
  { label: '邮箱域名', value: 'email_domain' },
  { label: 'GitHub 组织', value: 'github_org' },
  { label: 'GitHub 团队', value: 'github_team' }
]

const domainModeOptions = [
  { label: '等于该域名', value: 'exact' },
  { label: '等于该域名或其子域', value: 'subdomains' }
]

function add() {
  emit('update:modelValue', [...props.modelValue, emptyCondition(newType.value)])
}

function remove(index: number) {
  const next = props.modelValue.slice()
  next.splice(index, 1)
  emit('update:modelValue', next)
}

function update(index: number, patch: Partial<RuleCondition>) {
  emit(
    'update:modelValue',
    props.modelValue.map((item, i) => (i === index ? { ...item, ...patch } : item))
  )
}
</script>
