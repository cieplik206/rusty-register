<!-- Ported from resources/views/admin/components/shimmer/reporting/graph.html -->
<script setup lang="ts">
defineProps<{ count?: any }>()
</script>

<template>
    <div class="flex gap-1.5">
        <div class="grid">
            <template v-for="(i, idx1) in $values($range(1, (10 + 1)))" :key="idx1">
    <div class="shimmer h-3.75 w-9.75"></div>
            </template>
    </div>

        <div class="grid w-full gap-1.5">
            <div class="flex aspect-[3.23/1] w-full items-end border-b border-l pl-2.5 dark:border-gray-800">
                <div class="flex aspect-[3.23/1] w-full items-end justify-between gap-5 max-lg:gap-4 max-sm:gap-2.5">
                    <template v-for="(i, idx1) in $values($range(1, ($props.count + 1)))" :key="idx1">
    <div
                            class="shimmer flex w-full"
                            :style="`height: ${$rand(10, 100)}%`"
                        ></div>
                    </template>
    </div>
            </div>

            <div class="flex justify-between gap-5 pl-2.5 max-lg:gap-4 max-sm:gap-2.5">
                <template v-for="(i, idx1) in $values($range(1, ($props.count + 1)))" :key="idx1">
    <div class="shimmer flex h-3.75 w-full"></div>
                </template>
    </div>
        </div>
    </div>
</template>
