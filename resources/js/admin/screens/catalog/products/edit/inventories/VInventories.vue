<!-- `v-inventories`, ported from resources/views/admin/catalog/products/edit/inventories.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $truthy } from '@admin/runtime'

export default defineComponent({
    name: 'VInventories',
    data() {
        return {
            manageStock: `${$truthy($props().product?.manage_stock)}`,
        }
    },

    mounted: function() {
        let self = this;

        document.getElementById('manage_stock').addEventListener('change', function(e) {
            self.manageStock = e.target.checked;
        });
    }
})
</script>

<template>
    <div v-show="manageStock">
        <slot></slot>
    </div>
</template>
