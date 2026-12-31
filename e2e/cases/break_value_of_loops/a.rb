value = while rand > 0.5
          break 1
        end
value.no_such_method

value = until rand > 0.5
          break "a" if rand > 0.2
          break
        end
value.no_such_method

value = (begin
  break :symbol if rand > 0.2
end while rand > 0.5)
value.no_such_method

value = for i in [1, 2]
          break i.to_s if i > 1
          next 3
        end
value.no_such_method

for j in 3
  break j
end

# @type var numbers: Array[Integer]
numbers = while true
            break []
          end
