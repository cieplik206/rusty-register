<!-- `v-description`, ported from resources/views/admin/catalog/categories/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $translatable } from '@admin/runtime'

export default defineComponent({
    name: 'VDescription',
    data() {
        return {
            isDescriptionRequired: true,

            displayMode: `${($translatable($props().category))?.display_mode}`,
        };
    },

    mounted() {
        this.isDescriptionRequired = this.displayMode !== 'products_only';

        this.$nextTick(() => {
            document.querySelector('#display_mode').addEventListener('change', (e) => {
                this.isDescriptionRequired = e.target.value !== 'products_only';
            });
        });
    },
})
</script>

<template>
    <div>
       <slot :is-description-required="isDescriptionRequired"></slot>
    </div>
</template>
