<!-- Ported from resources/views/admin/components/shimmer/tree/index.html -->
<script setup lang="ts">

</script>

<template>
    <template v-for="(j, idx1) in $iter($range(0, 3))" :key="idx1">
    <div>
            <!-- Group Container -->
            <div class="flex items-center">
                <!-- Toggle -->
                <div class="shimmer mr-1 h-4 w-4"></div>

                <!-- Group Name -->
                <div class="group_node flex max-w-max gap-1.5 py-1.5 ltr:pr-1.5 rtl:pl-1.5">
                    <div class="shimmer h-5.25 w-5"></div>

                    <div class="shimmer h-5.25 w-5"></div>

                    <div class="shimmer h-5.25 w-26.25"></div>
                </div>
            </div>

            <!-- Group Attributes -->
            <div class="ltr:ml-11 rtl:mr-11">
                <template v-for="(k, idx2) in $iter($range(0, 5))" :key="idx2">
    <div class="flex max-w-max gap-1.5 py-1.5 ltr:pr-1.5 rtl:pl-1.5">
                        <div class="shimmer h-5.25 w-5"></div>

                        <div class="shimmer h-5.25 w-5"></div>

                        <div class="shimmer h-5.25 w-26.25"></div>
                    </div>
                </template>
    </div>
        </div>
    </template>
</template>
