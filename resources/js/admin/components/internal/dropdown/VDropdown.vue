<!-- hand-maintained: Escape closes the menu and hands the focus back to its toggle.
     `v-dropdown`, ported from resources/views/admin/components/dropdown/index.html -->
<script lang="ts">
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VDropdown',
    props: {
        position: String,

        fitToggle: {
            type: Boolean,
            required: false,
            default: false,
        },

        closeOnClick: {
            type: Boolean,
            required: false,
            default: true
        },
    },

    data() {
        return {
            toggleBlockWidth: 0,

            toggleBlockHeight: 0,

            isActive: false,
        };
    },

    created() {
        window.addEventListener('click', this.handleFocusOut);
    },

    mounted() {
        this.toggleBlockWidth = this.$refs.toggleBlock.clientWidth;

        this.toggleBlockHeight = this.$refs.toggleBlock.clientHeight;
    },

    beforeDestroy() {
        window.removeEventListener('click', this.handleFocusOut);
    },

    computed: {
        positionStyles() {
            /**
             * Sizing is the same wherever the panel hangs, so it is shared and the switch
             * below only decides which corner it is anchored to.
             */
            const sizeStyles = [
                `min-width: ${this.toggleBlockWidth}px`,
                this.fitToggle ? `max-width: ${this.toggleBlockWidth}px` : '',
            ];

            switch (this.position) {
                case 'bottom-right':
                    return [
                        ...sizeStyles,
                        `top: ${this.toggleBlockHeight}px`,
                        'right: 0',
                    ];

                case 'top-left':
                    return [
                        ...sizeStyles,
                        `bottom: ${this.toggleBlockHeight * 2}px`,
                        'left: 0',
                    ];

                case 'top-right':
                    return [
                        ...sizeStyles,
                        `bottom: ${this.toggleBlockHeight * 2}px`,
                        'right: 0',
                    ];

                default:
                    return [
                        ...sizeStyles,
                        `top: ${this.toggleBlockHeight}px`,
                        'left: 0',
                    ];
            }
        },
    },

    methods: {
        toggle() {
            this.isActive = ! this.isActive;

            /**
             * Re-measure on open so the width is correct even when the dropdown mounted while
             * hidden (e.g. inside a closed filter drawer), which `fitToggle` relies on.
             */
            if (this.isActive) {
                this.toggleBlockWidth = this.$refs.toggleBlock.clientWidth;

                this.toggleBlockHeight = this.$refs.toggleBlock.clientHeight;
            }
        },

        /**
         * Escape closes an open menu and puts the focus back on the toggle that opened it.
         */
        closeOnEscape(e: KeyboardEvent) {
            if (! this.isActive) {
                return;
            }

            e.stopPropagation();

            this.isActive = false;

            this.$refs.toggleBlock.querySelector('button, a, [tabindex]')?.focus();
        },

        handleFocusOut(e: FocusEvent) {
            if (! this.$el.contains(e.target) || (this.closeOnClick && this.$el.children[1].contains(e.target))) {
                this.isActive = false;
            }
        },
    },
})
</script>

<template>
    <div @keydown.esc="closeOnEscape">
        <div
            class="flex select-none"
            ref="toggleBlock"
            :data-expanded="isActive ? 'true' : 'false'"
            @click="toggle()"
        >
            <slot name="toggle">Toggle</slot>
        </div>

        <transition
            tag="div"
            name="dropdown"
            enter-active-class="transition duration-100 ease-out"
            enter-from-class="scale-95 transform opacity-0"
            enter-to-class="scale-100 transform opacity-100"
            leave-active-class="transition duration-75 ease-in"
            leave-from-class="scale-100 transform opacity-100"
            leave-to-class="scale-95 transform opacity-0"
        >
            <div
                class="absolute z-20 w-max rounded-sm bg-white shadow-[0px_8px_10px_0px_rgba(0,0,0,0.20),0px_6px_30px_0px_rgba(0,0,0,0.12),0px_16px_24px_0px_rgba(0,0,0,0.14)] dark:bg-gray-900"
                :style="positionStyles"
                v-show="isActive"
            >
                <slot name="content"></slot>

                <slot name="menu"></slot>
            </div>
        </transition>
    </div>
</template>
