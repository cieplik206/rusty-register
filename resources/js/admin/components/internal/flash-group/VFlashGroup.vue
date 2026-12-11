<!-- `v-flash-group`, ported from resources/views/admin/components/flash-group/index.html -->
<script>
import { defineComponent } from 'vue'
import VFlashItem from './item/VFlashItem.vue'

export default defineComponent({
    name: 'VFlashGroup',
    components: { VFlashItem },

    data() {
        return {
            uid: 0,

            flashes: []
        }
    },

    created() {

        this.registerGlobalEvents();
    },

    methods: {
        add(flash) {
            flash.uid = this.uid++;

            this.flashes.push(flash);
        },

        remove(flash) {
            let index = this.flashes.indexOf(flash);

            this.flashes.splice(index, 1);
        },

        registerGlobalEvents() {
            this.$emitter.on('add-flash', this.add);
        },
    }
})
</script>

<template>
            <transition-group
                tag='div'
                name="flash-group"
                enter-from-class="ltr:translate-x-full rtl:-translate-x-full"
                enter-active-class="transform transition duration-200 ease-in-out"
                enter-to-class="ltr:translate-x-0 rtl:-translate-x-0"
                leave-from-class="ltr:translate-x-0 rtl:-translate-x-0"
                leave-active-class="transform transition duration-200 ease-in-out"
                leave-to-class="ltr:translate-x-full rtl:-translate-x-full"
                class='fixed top-5 z-110 grid justify-items-end gap-2.5 ltr:right-5 rtl:left-5'
            >
                <v-flash-item
        v-for='flash in flashes'
        :key='flash.uid'
        :flash="flash"
        @onRemove="remove($event)"
    >
    </v-flash-item>

            </transition-group>
</template>
