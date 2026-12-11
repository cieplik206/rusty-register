<!-- Ported from resources/views/admin/components/shimmer/dashboard/top-selling-products.html -->
<script setup lang="ts">

</script>

<template>
    <div class="border-b dark:border-gray-800">
        <div class="flex items-center justify-between p-4">
            <div class="shimmer h-4.25 w-39.25"></div>

            <div class="shimmer h-4.25 w-20.75"></div>
        </div>

        <div class="flex flex-col">
            <template v-for="(i, idx1) in $iter($range(1, (3 + 1)))" :key="idx1">
    <div class="flex gap-2.5 border-b p-4 last:border-b-0 dark:border-gray-800">
                    <!-- Product Image -->
                    <div class="shimmer h-16.25 w-16.25 rounded-sm"></div>

                    <!-- Product Details -->
                    <div class="flex w-62.75 flex-col gap-1.5">
                        <!-- Product Name -->
                        <div class="shimmer h-4.25 w-full"></div>

                        <div class="flex justify-between">
                            <!-- Product Price -->
                            <div class="shimmer h-4.25 w-13"></div>

                            <!-- Grand Total -->
                            <div class="shimmer h-4.25 w-18"></div>
                        </div>
                    </div>
                </div>
            </template>
    </div>
    </div>
</template>
