<!-- `v-description`, ported from resources/views/admin/catalog/categories/create.html -->
<script>
import { defineComponent } from 'vue'
import { $old } from '@admin/runtime'

export default defineComponent({
    name: 'VDescription',
    data() {
        return {
            isDescriptionRequired: true,

            displayMode: `${($old('display_mode') ?? 'products_and_description')}`,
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
