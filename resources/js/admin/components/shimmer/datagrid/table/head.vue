<!-- Ported from resources/views/admin/components/shimmer/datagrid/table/head.html -->
<script setup lang="ts">
defineProps<{ actions?: any; card?: any; columns?: any; groupCount?: any; isMultiRow?: any; massAction?: any; template?: any }>()
</script>

<template>
    <template v-if="!$truthy($props.isMultiRow)">
        <div
            :class="$classList({ '0': 'row datagrid-head grid', 'datagrid-head-cards': $props.card })"        :style="`grid-template-columns: repeat(${$int($props.columns)}, minmax(150px, 1fr));`"
        >
            <template v-for="(column, idx1) in $iter($range(0, $int($props.columns)))" :key="idx1">
    <template v-if="$truthy($props.massAction) && !$truthy(column)">
    <div class="shimmer h-6.5 w-6"></div>
                </template><template v-else>
    <div :class="$classList({ '0': 'shimmer h-4.25 w-full max-w-25', 'place-self-end': ($truthy($props.actions) && column == ($int($props.columns) - 1)) })"></div>
                </template>
    </template>
    </div>
    </template><template v-else>
    <div
            :class="$classList({ '0': 'row datagrid-head grid', 'datagrid-head-cards': $props.card })"        :style="`grid-template-columns: ${$props.template};`"
        >
            <template v-for="(group, idx1) in $iter($range(0, $props.groupCount))" :key="idx1">
    <div class="flex items-center gap-2.5">
                    <template v-if="$truthy($props.massAction) && !$truthy(group)">
    <div class="shimmer h-6 w-6 shrink-0"></div>
                    </template>
                    <div class="shimmer h-4.25 w-full max-w-50"></div>
                </div>
            </template>
    </div>
    </template>
</template>
