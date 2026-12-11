<!-- Ported from resources/views/admin/components/shimmer/reporting/sales/abandoned-carts.html -->
<script setup lang="ts">

</script>

<template>
    <!-- Abandoned Cart Shimmer -->
    <div class="box-shadow relative flex-1 rounded-sm bg-white p-4 dark:bg-gray-900">
        <!-- Header -->
        <div class="mb-4 flex items-center justify-between">
            <div class="shimmer h-4.25 w-37.5"></div>

            <div class="shimmer h-5.25 w-19.75"></div>
        </div>

        <div class="grid gap-4">
            <div class="flex justify-between gap-4">
                <div class="grid gap-1">
                    <div class="shimmer h-4.25 w-22.5"></div>

                    <div class="shimmer h-4.25 w-29.25"></div>

                    <div class="shimmer h-4.25 w-18.75"></div>
                </div>

                <div class="grid gap-1">
                    <div class="shimmer h-4.25 w-22.5"></div>

                    <div class="shimmer h-4.25 w-29.25"></div>

                    <div class="shimmer h-4.25 w-18.75"></div>
                </div>

                <div class="grid gap-1">
                    <div class="shimmer h-4.25 w-22.5"></div>

                    <div class="shimmer h-4.25 w-29.25"></div>

                    <div class="shimmer h-4.25 w-18.75"></div>
                </div>
            </div>

            <div class="shimmer mb-4 h-4.25 w-37.5"></div>

            <!-- Progress Bar Shimmer -->
            <Shimmer name="reporting.progress-bar" />
    </div>
    </div>
</template>
