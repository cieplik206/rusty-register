<!-- Ported from resources/views/admin/components/shimmer/header/mega-search/categories.html -->
<script setup lang="ts">

</script>

<template>
    <template v-for="(i, idx1) in $iter($range(0, 3))" :key="idx1">
    <div class="border-b border-slate-300 p-4 dark:border-gray-800">
            <p class="shimmer h-4.25 w-37.5"></p>
        </div>
    </template>
</template>
