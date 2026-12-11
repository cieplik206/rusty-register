<!-- Ported from resources/views/admin/components/shimmer/reporting/products/last-search-terms.html -->
<script setup lang="ts">

</script>

<template>
    <!-- Last Search Terms Shimmer -->
    <div class="box-shadow relative flex-1 rounded-sm bg-white p-4 dark:bg-gray-900">
        <!-- Header -->
        <div class="mb-4 flex items-center justify-between">
            <div class="shimmer h-4.25 w-37.5"></div>

            <div class="shimmer h-5.25 w-19.75"></div>
        </div>

        <!-- Tabel Shimmer -->
        <div class="table-responsive box-shadow grid w-full overflow-hidden rounded-sm bg-white dark:bg-gray-900">
            <Shimmer name="datagrid.table.head" :columns="3" :actions="false" />
            <Shimmer name="datagrid.table.body" :columns="3" :rows="5" :actions="false" />
    </div>
    </div>
</template>
