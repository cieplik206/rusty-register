<!-- Ported from resources/views/admin/components/shimmer/header/mega-search/customers.html -->
<script setup lang="ts">

</script>

<template>
    <template v-for="(i, idx1) in $iter($range(0, 3))" :key="idx1">
    <div class="flex justify-between gap-2.5 border-b border-slate-300 p-4 dark:border-gray-800">
            <div class="grid place-content-start gap-1.5">
                <p class="shimmer h-4.25 w-87.5"></p>
                <p class="shimmer h-4.25 w-37.5"></p>
            </div>
        </div>
    </template>
</template>
