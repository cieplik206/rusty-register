<!-- Ported from resources/views/admin/components/shimmer/datagrid/table/body.html -->
<script setup lang="ts">
defineProps<{ actions?: any; card?: any; columns?: any; groups?: any; imageGroup?: any; indent?: any; isMultiRow?: any; massAction?: any; mobileImage?: any; mobileLines?: any; rows?: any; template?: any }>()
</script>

<template>
    <template v-for="(i, idx1) in $iter($range(0, $int($props.rows)))" :key="idx1">
    <template v-if="!$truthy($props.isMultiRow)">
            <div
                :class="$classList({ '0': 'row grid gap-2.5 border-b px-4 py-4 text-gray-600 dark:border-gray-800 dark:text-gray-300', 'datagrid-card': $props.card })"            :style="`grid-template-columns: repeat(${$int($props.columns)}, minmax(150px, 1fr));`"
            >
                <template v-for="(column, idx2) in $iter($range(0, $int($props.columns)))" :key="idx2">
    <template v-if="$truthy($props.massAction) && !$truthy(column)">
    <div class="shimmer mb-0.5 h-6 w-6"></div>
                    </template><template v-else-if="$truthy($props.actions) && column == ($int($props.columns) - 1)">
    <div class="flex gap-2.5 place-self-end">
                            <div class="shimmer h-6 w-6 p-1.5"></div>

                            <div class="shimmer h-6 w-6 p-1.5"></div>
                        </div>
                    </template><template v-else>
    <div class="shimmer h-4.25 w-full max-w-25"></div>
                    </template>
    </template>
    </div>
        </template><template v-else>
    <div
                :class="$classList({ '0': 'row grid gap-2.5 border-b px-4 py-2.5 text-gray-600 dark:border-gray-800 dark:text-gray-300', 'datagrid-card': $props.card })"            :style="`grid-template-columns: ${$props.template};`"
            >
                <template v-if="$truthy($props.mobileLines)">
                    <div class="block md:hidden">
                        <div class="flex items-start justify-between gap-3">
                            <div class="flex w-full items-start gap-2.5">
                                <template v-if="$truthy($props.massAction)">
    <div class="shimmer mt-0.5 h-6 w-6 shrink-0"></div>
                                </template>
                                <template v-if="$truthy($props.mobileImage)">
    <div class="shimmer h-12 w-12 shrink-0 rounded-sm"></div>
                                </template>
                                <div class="flex w-full flex-col gap-1.5">
                                    <template v-for="(line, idx2) in $iter($range(0, $int($props.mobileLines)))" :key="idx2">
    <div :class="$classList({ '0': 'shimmer w-full', 'h-4.75 max-w-50': !$truthy(line), 'h-4.25 max-w-37.5': line })"></div>
                                    </template>
    </div>
                            </div>

                            <div class="flex shrink-0 gap-1.5">
                                <div class="shimmer h-6 w-6"></div>

                                <div class="shimmer h-6 w-6"></div>
                            </div>
                        </div>
                    </div>
                </template>
                <div :class="$classList({ 'contents': !$truthy($props.mobileLines), 'hidden md:contents': $props.mobileLines })">
                    <template v-for="([index, lines], idx2) in $entries($props.groups)" :key="idx2">
    <div :class="$classList({ '0': 'flex gap-2.5', 'ps-8 md:ps-0': ($truthy($props.indent) && $truthy(index)) })">
                            <template v-if="$truthy($props.massAction) && !$truthy(index)">
    <div class="shimmer h-6 w-6 shrink-0"></div>
                            </template>
                            <template v-if="index == $props.imageGroup">
    <div class="shimmer h-15 w-15 shrink-0 rounded-sm"></div>
                            </template>
                            <div class="flex w-full flex-col gap-1.5">
                                <template v-for="(line, idx3) in $iter($range(0, lines))" :key="idx3">
    <div :class="$classList({ '0': 'shimmer w-full', 'h-4.75 max-w-62.5': !$truthy(line), 'h-4.25 max-w-37.5': line })"></div>
                                </template>
    </div>
                        </div>
                    </template>
    </div>
            </div>
        </template></template>
</template>
