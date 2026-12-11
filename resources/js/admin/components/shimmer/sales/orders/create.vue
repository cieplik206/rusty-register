<!-- Ported from resources/views/admin/components/shimmer/sales/orders/create.html -->
<script setup lang="ts">

</script>

<template>
    <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
        <!-- Left Container -->
        <div class="flex flex-1 flex-col gap-2 overflow-y-auto max-xl:flex-auto">
            <!-- Cart Items Shimmer Effect -->
            <Shimmer name="sales.orders.create.cart.items" />
    </div>

        <!-- Right Container -->
        <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
            <!-- Cart Items Shimmer Effect -->
            <Shimmer name="sales.orders.create.items" />
            <!-- Wishlist Items Shimmer Effect -->
            <Shimmer name="sales.orders.create.items" />
            <!-- Compare Items Shimmer Effect -->
            <Shimmer name="sales.orders.create.items" />
            <!-- Recent Order Items Shimmer Effect -->
            <Shimmer name="sales.orders.create.items" />
    </div>
    </div>
</template>
