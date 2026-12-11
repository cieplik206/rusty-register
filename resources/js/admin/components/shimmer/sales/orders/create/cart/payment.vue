<!-- Ported from resources/views/admin/components/shimmer/sales/orders/create/cart/payment.html -->
<script setup lang="ts">

</script>

<template>
    <template v-for="(i, idx1) in $iter($range(1, (4 + 1)))" :key="idx1">
    <!-- Infomration -->
        <div class="flex items-center gap-2 border-b p-4 last:border-b-0 dark:border-gray-800">
            <div class="shimmer h-6 w-6"></div>

            <div class="shimmer h-4.25 w-17.5"></div>
        </div>
    </template>
</template>
