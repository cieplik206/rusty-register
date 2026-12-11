<!-- hand-maintained: keyboard and focus handling added; the converter leaves this file alone.
     `v-modal`, ported from resources/views/admin/components/modal/index.html -->
<script lang="ts">
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VModal',
    props: ['isActive', 'panelClass'],

    data() {
        return {
            isOpen: this.isActive,
        };
    },

    methods: {
        toggle() {
            this.isOpen = ! this.isOpen;

            if (this.isOpen) {
                document.body.style.overflow = 'hidden';
            } else {
                document.body.style.overflow = 'auto';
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
    }
})
</script>

<template>
    <div>
        <div @click="toggle">
            <slot name="toggle">
            </slot>
        </div>

        <transition
            tag="div"
            name="modal-overlay"
            enter-class="duration-300 ease-out"
            enter-from-class="opacity-0"
            enter-to-class="opacity-100"
            leave-class="duration-200 ease-in"
            leave-from-class="opacity-100"
            leave-to-class="opacity-0"
        >
            <div
                class="fixed inset-0 z-80 bg-gray-500/50 transition-opacity"
                v-show="isOpen"
            ></div>
        </transition>

        <transition
            tag="div"
            name="modal-content"
            enter-class="duration-300 ease-out"
            enter-from-class="translate-y-4 opacity-0 md:translate-y-0 md:scale-95"
            enter-to-class="translate-y-0 opacity-100 md:scale-100"
            leave-class="duration-200 ease-in"
            leave-from-class="translate-y-0 opacity-100 md:scale-100"
            leave-to-class="translate-y-4 opacity-0 md:translate-y-0 md:scale-95"
        >
            <div
                class="fixed inset-0 z-80 transform overflow-y-auto transition"
                v-if="isOpen"
            >
                <div class="flex min-h-screen items-end justify-center p-4 sm:items-center sm:p-0">
                    <div
                        role="dialog"
                        aria-modal="true"
                        v-focus-trap="close"
                        class="box-shadow relative z-10 w-screen rounded-lg bg-white dark:bg-gray-900 max-lg:mb-4 max-lg:mt-4 max-md:w-9/10"
                        :class="panelClass || 'max-w-142'"
                    >
                        <!-- Header Slot -->
                        <slot
                            name="header"
                            :toggle="toggle"
                            :isOpen="isOpen"
                        >
                        </slot>

                        <!-- Content Slot -->
                        <slot name="content"></slot>

                        <!-- Footer Slot -->
                        <slot name="footer"></slot>
                    </div>
                </div>
            </div>
        </transition>
    </div>
</template>
