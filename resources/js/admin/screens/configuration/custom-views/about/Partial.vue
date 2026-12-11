<!-- Ported from resources/views/admin/configuration/custom-views/about.html -->
<script setup lang="ts">
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <div class="grid grid-cols-2 items-start gap-4 max-lg:grid-cols-1">
        <template v-for="(column, idx1) in $values((partialScope.aboutColumns))" :key="idx1">
    <div class="flex flex-col gap-4">
                <template v-for="(card, idx2) in $values(column)" :key="idx2">
    <div class="rounded-sm border dark:border-gray-800">
                        <div class="flex items-center gap-2 border-b px-4 py-3 dark:border-gray-800">
                            <span :class="`${card?.['icon']} text-2xl text-gray-600 dark:text-gray-300`"></span>

                            <p class="font-semibold text-gray-800 dark:text-white">
                                {{ card?.['heading'] }}
                            </p>
                        </div>

                        <div class="grid px-4 py-1">
                            <template v-for="([label, value], idx3) in $entries(card?.['entries'])" :key="idx3">
    <div class="flex items-baseline justify-between gap-4 border-b py-2.5 last:border-b-0 dark:border-gray-800">
                                    <p class="shrink-0 text-sm text-gray-600 dark:text-gray-300">
                                        {{ label }}
                                    </p>

                                    <p class="flex items-center gap-1.5 wrap-anywhere text-sm font-semibold text-gray-800 ltr:text-right rtl:text-left dark:text-white">
                                        <template v-if="$truthy((((((((card !== undefined) && !(card == null)) && (card?.['health'] !== undefined)) && !(card?.['health'] == null)) && (card?.['health']?.[label] !== undefined)) && !(card?.['health']?.[label] == null) ? card?.['health']?.[label] : null)))">
    <span :class="$classList({ '0': 'h-1.5 w-1.5 shrink-0 rounded-full', 'bg-emerald-500': ((((((((card !== undefined) && !(card == null)) && (card?.['health'] !== undefined)) && !(card?.['health'] == null)) && (card?.['health']?.[label] !== undefined)) && !(card?.['health']?.[label] == null) ? card?.['health']?.[label] : null)) == 'good'), 'bg-red-500': ((((((((card !== undefined) && !(card == null)) && (card?.['health'] !== undefined)) && !(card?.['health'] == null)) && (card?.['health']?.[label] !== undefined)) && !(card?.['health']?.[label] == null) ? card?.['health']?.[label] : null)) != 'good') })"></span>
                                        </template>
                                        {{ value }}
                                    </p>
                                </div>
                            </template>
    </div>
                    </div>
                </template>
    </div>
        </template></div>
</template>
