<!-- `v-accordion`, ported from resources/views/admin/components/accordion/index.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VAccordion',
    props: [
        'isActive',
    ],

    data() {
        return {
            isOpen: this.isActive,
        };
    },

    methods: {
        /**
         * Open or close the accordion, telling the parent which it now is.
         */
        toggle() {
            this.isOpen = ! this.isOpen;

            this.$emit('toggle', { isActive: this.isOpen });
        },
    },
})
</script>

<template>
    <div>
        <slot
            name="header"
            :toggle="toggle"
            :isOpen="isOpen"
        >
            Default Header
        </slot>

        <slot
            name="content"
            :isOpen="isOpen"
        >
            Default Content
        </slot>
    </div>
</template>
