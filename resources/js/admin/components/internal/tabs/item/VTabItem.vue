<!-- `v-tab-item`, ported from resources/views/admin/components/tabs/item.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VTabItem',
    props: ['title', 'isSelected'],

    data() {
        return {
            isActive: false
        }
    },

    mounted() {
        this.isActive = this.isSelected;

        /**
         * On mounted, pushing element to its parents component.
         */
        this.$parent.$data.tabs.push(this);
    }
})
</script>

<template>
    <div
        v-if="isActive"
        class="animate-[on-fade_0.5s_ease-in-out]"
    >
        <slot></slot>
    </div>
</template>
