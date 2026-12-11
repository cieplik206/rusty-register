<!-- hand-maintained: keyboard and focus handling added; the converter leaves this file alone.
     `v-drawer`, ported from resources/views/admin/components/drawer/index.html -->
<script lang="ts">
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VDrawer',
    props: [
        'isActive',
        'position',
        'width'
    ],

    data() {
        return {
            isOpen: this.isActive,
        };
    },

    watch: {
        isActive: function(newVal, oldVal) {
            this.isOpen = newVal;
        }
    },

    computed: {
        enterFromLeaveToClasses() {
            if (this.position == 'top') {
                return '-translate-y-full';
            } else if (this.position == 'bottom') {
                return 'translate-y-full';
            } else if (this.position == 'left') {
                return 'ltr:-translate-x-full rtl:translate-x-full';
            } else if (this.position == 'right') {
                return 'ltr:translate-x-full rtl:-translate-x-full';
            }
        }
    },

    methods: {
        toggle() {
            this.isOpen = ! this.isOpen;

            if (this.isOpen) {
                document.body.style.overflow = 'hidden';
            } else {
                document.body.style.overflow ='auto';
            }

            this.$emit('toggle', { isActive: this.isOpen });
        },

        open() {
            this.isOpen = true;

            document.body.style.overflow = 'hidden';

            this.$emit('open', { isActive: this.isOpen });
        },

        close() {
            this.isOpen = false;

            document.body.style.overflow = 'auto';

            this.$emit('close', { isActive: this.isOpen });
        }
    },
})
</script>

<template>
    <div>
        <!-- Toggler -->
        <div @click="open">
            <slot name="toggle">
            </slot>
        </div>

        <!-- Overlay -->
        <transition
            tag="div"
            name="drawer-overlay"
            enter-class="ease-out duration-300"
            enter-from-class="opacity-0"
            enter-to-class="opacity-100"
            leave-class="ease-in duration-200"
            leave-from-class="opacity-100"
            leave-to-class="opacity-0"
        >
            <div
                class="fixed inset-0 z-60 bg-gray-500/50 transition-opacity"
                v-show="isOpen"
                @click="close"
            ></div>
        </transition>

        <!-- Content -->
        <transition
            tag="div"
            name="drawer"
            :enter-from-class="enterFromLeaveToClasses"
            enter-active-class="transform transition duration-200 ease-in-out"
            enter-to-class="translate-x-0"
            leave-from-class="translate-x-0"
            leave-active-class="transform transition duration-200 ease-in-out"
            :leave-to-class="enterFromLeaveToClasses"
        >
            <div
                role="dialog"
                aria-modal="true"
                v-focus-trap="close"
                class="fixed z-70 bg-white dark:bg-gray-900 max-sm:w-full!"
                :class="{
                    'inset-x-0 top-0': position == 'top',
                    'inset-x-0 bottom-0': position == 'bottom',
                    'inset-y-0 ltr:right-0 rtl:left-0': position == 'right',
                    'inset-y-0 ltr:left-0 rtl:right-0': position == 'left'
                }"
                :style="'width:' + width"
                v-if="isOpen"
            >
                <div class="pointer-events-auto h-full w-full overflow-auto bg-white dark:bg-gray-900">
                    <div class="flex h-full w-full flex-col">
                        <div class="min-h-0 min-w-0 flex-1 overflow-auto">
                            <div class="flex h-full flex-col">
                                <!-- Header Slot-->
                                <slot
                                    name="header"
                                    :close="close"
                                >
                                </slot>

                                <!-- Content Slot -->
                                <slot name="content"></slot>

                                <!-- Footer Slot -->
                                <slot name="footer"></slot>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </transition>
    </div>
</template>
